use crate::{domain::*, media, models, nemotron, protocol::*, subtitles, Store};
use anyhow::{ensure, Context, Result};
use fs2::FileExt;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
};
use tokio_util::sync::CancellationToken;

pub type Progress<'a> = &'a (dyn Fn(&str, f64, &str) + Send + Sync);

pub fn worker_path(device: &Device) -> PathBuf {
    if let Some(p) = std::env::var_os(format!(
        "SUBSGEN_WORKER_{}",
        device.to_string().to_uppercase()
    )) {
        return p.into();
    }
    let name = match device {
        Device::Cpu | Device::Auto => "subsgen-worker".into(),
        _ => format!("subsgen-worker-{device}"),
    };
    let specialized = media::executable(&name);
    if specialized.is_file() {
        specialized
    } else {
        media::executable("subsgen-worker")
    }
}

struct WorkerSession {
    child: tokio::process::Child,
    _pid_guard: crate::ChildPidGuard,
    stdin: tokio::process::ChildStdin,
    reader: BufReader<tokio::process::ChildStdout>,
    drain: tokio::task::JoinHandle<()>,
}
impl WorkerSession {
    fn start(device: &Device) -> Result<Self> {
        let mut child = Command::new(worker_path(device))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .context(
                "Cannot start inference worker; place subsgen-worker beside the application",
            )?;
        let pid_guard = crate::ChildPidGuard::register(child.id());
        let stdin = child.stdin.take().context("Worker stdin unavailable")?;
        let stdout = child.stdout.take().context("Worker stdout unavailable")?;
        let stderr = child.stderr.take().context("Worker stderr unavailable")?;
        // Drain diagnostics so native logging cannot deadlock inference. Do not log
        // potentially sensitive native output; only report structured errors.
        let drain = tokio::spawn(async move {
            let mut reader = stderr;
            let mut b = [0u8; 4096];
            while reader.read(&mut b).await.unwrap_or(0) > 0 {}
        });
        Ok(Self {
            child,
            _pid_guard: pid_guard,
            stdin,
            reader: BufReader::new(stdout),
            drain,
        })
    }
    async fn stop(&mut self) {
        let _ = self.child.kill().await;
        let _ = self.child.wait().await;
        self.drain.abort();
    }
    async fn call(
        &mut self,
        request: &JobRequest,
        cancel: &CancellationToken,
        progress: Progress<'_>,
    ) -> Result<Option<DeviceCapabilities>> {
        let mut bytes = serde_json::to_vec(request)?;
        bytes.push(b'\n');
        self.stdin.write_all(&bytes).await?;
        let mut line = Vec::new();
        loop {
            line.clear();
            let mut limited = (&mut self.reader).take((MAX_MESSAGE_BYTES + 1) as u64);
            let count = tokio::select! {
                _=cancel.cancelled()=>{
                    let _=self.stdin.write_all(format!("{{\"cancel\":true,\"job_id\":\"{}\"}}\n",request.job_id).as_bytes()).await;
                    if tokio::time::timeout(Duration::from_secs(3),self.child.wait()).await.is_err() {self.stop().await;}
                    self.drain.abort();anyhow::bail!("Cancelled");
                },
                n=limited.read_until(b'\n',&mut line)=>n?,
            };
            ensure!(
                count > 0,
                "Inference worker exited without completing the stage"
            );
            ensure!(
                count <= MAX_MESSAGE_BYTES,
                "Worker sent an oversized message"
            );
            let event: JobEvent = match serde_json::from_slice(&line) {
                Ok(e) => e,
                Err(_) => continue,
            };
            ensure!(
                request.accepts(&event),
                "Rejected mismatched or obsolete worker response"
            );
            match event.payload {
                EventPayload::Progress {
                    stage,
                    fraction,
                    message,
                } => progress(&stage, fraction.clamp(0., 1.), &message),
                EventPayload::Completed { artifact } => {
                    let expected = match &request.task {
                        WorkerTask::Transcribe { output, .. }
                        | WorkerTask::Translate { output, .. } => Some(output),
                        _ => None,
                    };
                    ensure!(
                        expected == Some(&artifact) && artifact.is_file(),
                        "Worker returned an unexpected or missing artifact"
                    );
                    return Ok(None);
                }
                EventPayload::Capabilities { capabilities: c } => return Ok(Some(c)),
                EventPayload::Failed { message, .. } => anyhow::bail!(message),
                EventPayload::Cancelled => anyhow::bail!("Cancelled"),
            }
        }
    }
}
impl Drop for WorkerSession {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
        self.drain.abort();
    }
}
pub async fn worker(
    request: &JobRequest,
    device: &Device,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<Option<DeviceCapabilities>> {
    let mut session = WorkerSession::start(device)?;
    let result = session.call(request, cancel, progress).await;
    session.stop().await;
    result
}

pub async fn capabilities() -> Result<DeviceCapabilities> {
    let request = JobRequest {
        version: PROTOCOL_VERSION,
        job_id: new_id(),
        project_id: new_id(),
        revision: 0,
        task: WorkerTask::Capabilities,
    };
    let mut available = tokio::time::timeout(
        Duration::from_secs(15),
        worker(
            &request,
            &Device::Cpu,
            &CancellationToken::new(),
            &|_, _, _| {},
        ),
    )
    .await
    .context("Worker capability check timed out")??
    .context("No capabilities returned")?;
    for device in [Device::Metal, Device::Cuda, Device::Vulkan] {
        if worker_path(&device) == worker_path(&Device::Cpu) {
            continue;
        }
        if let Ok(Ok(Some(extra))) = tokio::time::timeout(
            Duration::from_secs(10),
            worker(&request, &device, &CancellationToken::new(), &|_, _, _| {}),
        )
        .await
        {
            for d in extra.transcription {
                if !available.transcription.contains(&d) {
                    available.transcription.push(d);
                }
            }
            for d in extra.translation {
                if !available.translation.contains(&d) {
                    available.translation.push(d);
                }
            }
            available.notes.extend(extra.notes);
        } else {
            available
                .notes
                .push(format!("{device} worker could not initialize"));
        }
    }
    Ok(available)
}

fn auto_device(translation: bool) -> Device {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) && !translation {
        Device::Metal
    } else if !cfg!(target_os = "macos") && worker_path(&Device::Cuda) != worker_path(&Device::Cpu)
    {
        Device::Cuda
    } else if !translation && worker_path(&Device::Vulkan) != worker_path(&Device::Cpu) {
        Device::Vulkan
    } else {
        Device::Cpu
    }
}
#[derive(Default)]
struct Inference {
    session: Option<(Device, WorkerSession)>,
    failed: Vec<Device>,
}
impl Inference {
    async fn call(
        &mut self,
        request: &JobRequest,
        device: &Device,
        cancel: &CancellationToken,
        progress: Progress<'_>,
    ) -> Result<()> {
        if self.session.as_ref().is_none_or(|(d, _)| d != device) {
            if let Some((_, mut previous)) = self.session.take() {
                previous.stop().await;
            }
            self.session = Some((device.clone(), WorkerSession::start(device)?));
        }
        let result = self
            .session
            .as_mut()
            .unwrap()
            .1
            .call(request, cancel, progress)
            .await
            .map(|_| ());
        if result.is_err() {
            if let Some((_, mut previous)) = self.session.take() {
                previous.stop().await;
            }
        }
        result
    }
    async fn stop(&mut self) {
        if let Some((_, mut s)) = self.session.take() {
            s.stop().await;
        }
    }
}
async fn infer(
    client: &mut Inference,
    mut request: JobRequest,
    selection: &Device,
    translation: bool,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<()> {
    let mut selected = if *selection == Device::Auto {
        auto_device(translation)
    } else {
        selection.clone()
    };
    if *selection == Device::Auto && client.failed.contains(&selected) {
        selected = Device::Cpu;
    }
    let set = |r: &mut JobRequest, d: Device| match &mut r.task {
        WorkerTask::Transcribe { device, .. } | WorkerTask::Translate { device, .. } => *device = d,
        _ => {}
    };
    set(&mut request, selected.clone());
    match client.call(&request, &selected, cancel, progress).await {
        Ok(_) => Ok(()),
        Err(error)
            if *selection == Device::Auto && selected != Device::Cpu && !cancel.is_cancelled() =>
        {
            progress(
                "fallback",
                0.,
                &format!("{selected} unavailable ({error}); retrying unfinished work on CPU"),
            );
            client.failed.push(selected);
            set(&mut request, Device::Cpu);
            client
                .call(&request, &Device::Cpu, cancel, progress)
                .await?;
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn available_memory_bytes() -> u64 {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    system.available_memory()
}

fn check_memory(model: &models::ModelDescriptor) -> Result<()> {
    let available = available_memory_bytes();
    ensure!(available==0 || available>=model.min_memory_bytes,"{} needs at least {:.1} GB available memory; close other applications or select a smaller model",model.name,model.min_memory_bytes as f64/1e9);
    Ok(())
}

struct PreTranslateJob {
    source_language: String,
    target_language: String,
    text: String,
    key: String,
}

type PreTranslateOutput = (Vec<(String, PathBuf)>, Inference);

/// Runs CPU translation in a background worker while ASR runs on Metal/CoreML/GPU,
/// writing content-addressed cache artifacts that Stage 3 commits in one transaction.
struct ConcurrentTranslator {
    tx: Option<tokio::sync::mpsc::UnboundedSender<PreTranslateJob>>,
    handle: tokio::task::JoinHandle<Result<PreTranslateOutput>>,
    model_key: String,
    model_languages: Vec<String>,
    target_languages: Vec<String>,
    sent_groups: usize,
    sent_keys: std::collections::HashSet<String>,
    cache: PathBuf,
}

impl ConcurrentTranslator {
    #[allow(clippy::too_many_arguments)]
    fn maybe_start(
        root: &Path,
        cache: &Path,
        project: &Project,
        asr_model: &models::ModelDescriptor,
        options: &ProcessingOptions,
        snapshot: &ProjectSnapshot,
        job_id: &str,
        multi_window: bool,
        cancel: &CancellationToken,
    ) -> Option<Self> {
        let env_override = std::env::var("SUBSGEN_CONCURRENT_PIPELINE").ok();
        if env_override.as_deref() == Some("0") || !needs_translation(snapshot) {
            return None;
        }
        if !multi_window && env_override.as_deref() != Some("1") {
            return None;
        }
        let asr_accelerated = matches!(
            options.asr_device,
            Device::Metal | Device::Cuda | Device::Vulkan
        ) || (options.asr_device == Device::Auto
            && auto_device(false) != Device::Cpu);
        if !asr_accelerated && env_override.as_deref() != Some("1") {
            return None;
        }
        let (trans_model, trans_path) =
            models::resolve(&root.join("models"), &options.translation_model).ok()?;
        if !matches!(trans_model.family.as_str(), "m2m100" | "nllb" | "madlad") {
            return None;
        }
        let available = available_memory_bytes();
        let needed = asr_model
            .min_memory_bytes
            .saturating_add(trans_model.min_memory_bytes)
            .saturating_add(1_000_000_000);
        if available > 0 && available < needed {
            return None;
        }
        let model_key = models::key(&trans_model).ok()?;
        let model_languages = trans_model.languages.clone();
        let target_languages = project.target_languages.clone();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<PreTranslateJob>();
        let cache_bg = cache.to_path_buf();
        let family = trans_model.family.clone();
        let trans_device = options.translation_device.clone();
        // Reserve ~2 CPU threads for GPU/ANE dispatch & VAD when sharing the machine.
        let trans_threads = if options.threads >= 4 {
            options.threads - 2
        } else {
            options.threads
        }
        .max(1);
        let project_id = project.id.clone();
        let revision = project.revision;
        let job_id = job_id.to_owned();
        let cancel_bg = cancel.clone();
        let batch_size = std::env::var("SUBSGEN_TRANSLATION_BATCH")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(32)
            .clamp(1, 32);
        let handle = tokio::spawn(async move {
            let mut client = Inference::default();
            let mut completed: Vec<(String, PathBuf)> = Vec::new();
            let mut pending: Vec<PreTranslateJob> = Vec::new();
            loop {
                if cancel_bg.is_cancelled() {
                    break;
                }
                if pending.is_empty() {
                    match rx.recv().await {
                        Some(item) => pending.push(item),
                        None => break,
                    }
                    while let Ok(item) = rx.try_recv() {
                        pending.push(item);
                    }
                }
                pending.sort_by(|a, b| {
                    a.target_language
                        .cmp(&b.target_language)
                        .then(a.source_language.cmp(&b.source_language))
                        .then(a.text.len().cmp(&b.text.len()))
                });
                let first_src = pending[0].source_language.clone();
                let first_tgt = pending[0].target_language.clone();
                let count = pending
                    .iter()
                    .take(batch_size)
                    .take_while(|item| {
                        item.source_language == first_src && item.target_language == first_tgt
                    })
                    .count();
                let batch: Vec<PreTranslateJob> = pending.drain(..count).collect();
                let artifact = cache_bg.join(format!("pretranslate-{}.json", new_id()));
                let request = JobRequest {
                    version: PROTOCOL_VERSION,
                    job_id: job_id.clone(),
                    project_id: project_id.clone(),
                    revision,
                    task: WorkerTask::Translate {
                        model: trans_path.clone(),
                        family: family.clone(),
                        source_language: first_src,
                        target_language: first_tgt,
                        texts: batch.iter().map(|i| i.text.clone()).collect(),
                        device: Device::Cpu,
                        threads: trans_threads,
                        output: artifact.clone(),
                    },
                };
                if infer(
                    &mut client,
                    request,
                    &trans_device,
                    true,
                    &cancel_bg,
                    &|_, _, _| {},
                )
                .await
                .is_err()
                {
                    let _ = std::fs::remove_file(&artifact);
                    break;
                }
                let translated: Vec<String> = match std::fs::read(&artifact)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                {
                    Some(v) => v,
                    None => {
                        let _ = std::fs::remove_file(&artifact);
                        break;
                    }
                };
                let _ = std::fs::remove_file(&artifact);
                if translated.len() != batch.len() {
                    break;
                }
                for (item, text) in batch.into_iter().zip(translated) {
                    let saved = cache_bg.join(format!("{}.json", item.key));
                    if models::write_json_cache(&saved, &vec![text]).is_ok() {
                        completed.push((item.key, saved));
                    }
                }
                while let Ok(item) = rx.try_recv() {
                    pending.push(item);
                }
            }
            Ok((completed, client))
        });
        Some(Self {
            tx: Some(tx),
            handle,
            model_key,
            model_languages,
            target_languages,
            sent_groups: 0,
            sent_keys: std::collections::HashSet::new(),
            cache: cache.to_path_buf(),
        })
    }

    fn feed(&mut self, cues: &[Cue], detected: &str) {
        let Some(tx) = &self.tx else { return };
        let groups = subtitles::translation_groups(cues);
        // Hold back the final group while ASR is still streaming windows so boundary
        // cues that merge across windows produce identical group text to Stage 3.
        let limit = groups.len().saturating_sub(1);
        if limit <= self.sent_groups {
            return;
        }
        for indices in &groups[self.sent_groups..limit] {
            let source = cues[indices[0]]
                .source_language
                .as_deref()
                .unwrap_or(detected);
            if source == "auto" {
                continue;
            }
            if !self.model_languages.is_empty() && !self.model_languages.iter().any(|l| l == source)
            {
                continue;
            }
            let text = indices
                .iter()
                .map(|&i| cues[i].source_text.replace('\n', " "))
                .collect::<Vec<_>>()
                .join(" ");
            for target in &self.target_languages {
                if target == source {
                    continue;
                }
                if !self.model_languages.is_empty() && !self.model_languages.contains(target) {
                    continue;
                }
                let Ok(key) = models::key(&(
                    "translation-v2-beam-norepeat",
                    &self.model_key,
                    source,
                    target.as_str(),
                    &text,
                )) else {
                    continue;
                };
                if !self.sent_keys.insert(key.clone()) {
                    continue;
                }
                if self.cache.join(format!("{key}.json")).is_file() {
                    continue;
                }
                let _ = tx.send(PreTranslateJob {
                    source_language: source.to_owned(),
                    target_language: target.clone(),
                    text: text.clone(),
                    key,
                });
            }
        }
        self.sent_groups = limit;
    }

    async fn finish(mut self) -> (Vec<(String, PathBuf)>, Option<Inference>) {
        self.tx = None;
        match (&mut self.handle).await {
            Ok(Ok((completed, client))) => (completed, Some(client)),
            _ => (Vec::new(), None),
        }
    }
}
impl Drop for ConcurrentTranslator {
    fn drop(&mut self) {
        self.tx = None;
        self.handle.abort();
    }
}

#[derive(Debug, serde::Serialize, Default)]
pub struct Preflight {
    pub missing_models: Vec<String>,
    pub errors: Vec<String>,
}
fn needs_translation(snapshot: &ProjectSnapshot) -> bool {
    snapshot.project.target_languages.iter().any(|target| {
        if snapshot.cues.is_empty() {
            target != &snapshot.project.source_language
        } else {
            snapshot.cues.iter().any(|cue| {
                cue.source_language
                    .as_ref()
                    .unwrap_or(&snapshot.project.source_language)
                    != target
            })
        }
    })
}
impl Preflight {
    pub fn ready(&self) -> bool {
        self.missing_models.is_empty() && self.errors.is_empty()
    }
}
/// Run before extracting audio, starting workers, or creating a processing job.
pub fn preflight(
    root: &Path,
    snapshot: &ProjectSnapshot,
    options: &ProcessingOptions,
) -> Preflight {
    let mut report = Preflight::default();
    let mut required = Vec::new();
    let nvidia_asr = nemotron::is_nvidia_asr_id(&options.asr_model);
    if snapshot.cues.is_empty() || options.range.is_some() {
        required.push((options.asr_model.as_str(), "asr"));
        if !nvidia_asr {
            required.push(("silero-vad", "vad"));
        }
    }
    if options.diarize {
        required.push(("nemotron-3-diarization", "diarization"));
    }
    if (options.diarize || nvidia_asr) && !nemotron::executable().is_file() {
        report.errors.push(
            "NVIDIA runtime is missing. Install a SubsGen package containing nemo-speech.".into(),
        );
    }
    if needs_translation(snapshot) {
        required.push((&options.translation_model, "translation"));
    }
    for (id, family) in required {
        match models::resolve(&root.join("models"), id) {
            Err(_) => report.missing_models.push(id.to_owned()),
            Ok((model, _)) => {
                if (family == "translation"
                    && !matches!(model.family.as_str(), "m2m100" | "madlad" | "nllb"))
                    || (family == "asr" && !matches!(model.family.as_str(), "whisper" | "nemotron"))
                    || (!matches!(family, "translation" | "asr") && model.family != family)
                {
                    report.errors.push(format!("{id} is not a {family} model"));
                }
                if model.family == "nemotron" {
                    if !nemotron::executable().is_file()
                        && !report.errors.iter().any(|e| e.contains("nemo-speech"))
                    {
                        report.errors.push(
                            "NVIDIA runtime is missing. Install a SubsGen package containing nemo-speech."
                                .into(),
                        );
                    }
                    for language in std::iter::once(&snapshot.project.source_language).chain(
                        snapshot
                            .cues
                            .iter()
                            .filter_map(|c| c.source_language.as_ref()),
                    ) {
                        if model.id == "nemotron-3-5" {
                            if language == "auto" {
                                report.errors.push("Nemotron requires an explicit spoken language. Choose it when importing the video, or use Whisper for automatic language detection.".into());
                            } else if let Err(error) = nemotron::locale(language) {
                                report.errors.push(error.to_string());
                            }
                        } else if model.id == "parakeet-ctc-1-1b" {
                            if language != "auto" && language != "en" {
                                report.errors.push(format!(
                                    "Parakeet CTC 1.1B only supports English ('en'), not '{language}'. Select Parakeet TDT v3 or Whisper."
                                ));
                            }
                        } else if language == "auto" {
                            if needs_translation(snapshot) {
                                report.errors.push(format!(
                                    "{} requires an explicit spoken language when translating. Set the spoken language or use Whisper for Auto.",
                                    model.name
                                ));
                            }
                        } else if !model.languages.is_empty() && !model.languages.contains(language)
                        {
                            report.errors.push(format!(
                                "{} does not support source language '{language}'. Select Whisper or Nemotron 3.5.",
                                model.name
                            ));
                        }
                    }
                }
                if let Err(error) = check_memory(&model) {
                    report.errors.push(error.to_string());
                }
                if family == "translation" && !model.languages.is_empty() {
                    for language in &snapshot.project.target_languages {
                        if !model.languages.contains(language) {
                            report.errors.push(format!(
                                "{id} does not support target language '{language}'.{}",
                                if language == "ch" {
                                    " Use zh for Chinese."
                                } else {
                                    ""
                                }
                            ));
                        }
                    }
                }
            }
        }
    }
    report
}

pub async fn process(
    root: &Path,
    id: &str,
    options: ProcessingOptions,
    cancel: CancellationToken,
    progress: Progress<'_>,
) -> Result<ProjectSnapshot> {
    ensure!(
        (1..=256).contains(&options.threads),
        "Thread budget must be between 1 and 256"
    );
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("processing.lock"))?;
    lock.try_lock_exclusive()
        .context("Another processing job is active")?;
    let mut store = Store::open(root)?;
    let job_id = new_id();
    let initial = store.load(id)?;
    let report = preflight(root, &initial, &options);
    ensure!(
        report.ready(),
        "Processing cannot start. Install or repair models: {}. {}",
        report.missing_models.join(", "),
        report.errors.join(" ")
    );
    store.job(
        &job_id,
        id,
        initial.project.revision,
        "starting",
        "running",
        None,
    )?;
    store.job_options(&job_id, &options)?;
    let started = std::time::Instant::now();
    let timings = std::sync::Mutex::new((
        String::new(),
        started,
        std::collections::BTreeMap::<String, f64>::new(),
    ));
    let measured_progress = |stage: &str, fraction: f64, message: &str| {
        let mut timing = timings.lock().unwrap();
        if timing.0 != stage {
            let elapsed = timing.1.elapsed().as_secs_f64();
            let previous = timing.0.clone();
            if !previous.is_empty() {
                *timing.2.entry(previous).or_default() += elapsed;
            }
            timing.0 = stage.into();
            timing.1 = std::time::Instant::now();
        }
        drop(timing);
        progress(stage, fraction, message);
    };
    let result = process_inner(
        &mut store,
        initial.clone(),
        &job_id,
        &options,
        &cancel,
        &measured_progress,
    )
    .await;
    {
        let mut timing = timings.lock().unwrap();
        let previous = timing.0.clone();
        let elapsed = timing.1.elapsed().as_secs_f64();
        if !previous.is_empty() {
            *timing.2.entry(previous).or_default() += elapsed;
        }
        // Best-effort performance diagnostics contain no transcript or media path.
        if let Ok(cache) = store.cache(id) {
            let _ = models::write_json_cache(
                &cache.join("performance-latest.json"),
                &serde_json::json!({"job":job_id,"seconds":started.elapsed().as_secs_f64(),"stages":timing.2,"success":result.is_ok(),"threads":options.threads}),
            );
        }
    }
    if let Ok(after) = &result {
        if initial.cues != after.cues
            || initial.tracks != after.tracks
            || initial.speakers != after.speakers
            || initial.speaker_analysis != after.speaker_analysis
        {
            store.record_processing_history(&initial, after)?;
        }
    }
    let state = if cancel.is_cancelled() {
        "cancelled"
    } else if result.is_ok() {
        "completed"
    } else {
        "failed"
    };
    store.job(
        &job_id,
        id,
        store.load(id)?.project.revision,
        "finished",
        state,
        result.as_ref().err().map(|e| e.to_string()).as_deref(),
    )?;
    FileExt::unlock(&lock)?;
    result
}
async fn process_inner(
    store: &mut Store,
    mut snapshot: ProjectSnapshot,
    job_id: &str,
    options: &ProcessingOptions,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<ProjectSnapshot> {
    let mut inference = Inference::default();
    let project = snapshot.project.clone();
    ensure!(
        MediaFingerprint::read(&project.media_path).ok().as_ref()
            == Some(&project.media_fingerprint),
        "Source media is missing or changed; relink it before processing"
    );
    if let Some((start, end)) = options.range {
        ensure!(
            start >= 0 && end > start && end <= project.duration_ms,
            "Invalid reprocessing range"
        );
    }
    let cache = store.cache(&project.id)?;
    let audio = cache.join("speech.wav");
    let audio_key = models::key(&(
        "pcm-v2-preserve-gaps",
        &project.media_fingerprint,
        project.audio_stream,
        project.audio_offset_ms,
    ))?;
    if store.checkpoint(&project.id, &audio_key)?.is_none() {
        let available = fs2::available_space(&cache)?;
        ensure!(
            available > project.duration_ms.max(0) as u64 * 32 + 100_000_000,
            "Insufficient disk space for extracted speech audio"
        );
        progress("audio", 0., "Extracting speech audio");
        store.job_progress(job_id, "audio", 0.)?;
        media::extract(&project, &audio, options.threads, cancel).await?;
        store.set_checkpoint(&project.id, &audio_key, &audio)?;
    }
    if !cache.join("waveform.json").exists() {
        models::write_json_cache(
            &cache.join("waveform.json"),
            &media::waveform(&audio, options.threads)?,
        )?;
    }
    let mut pretranslator_client: Option<Inference> = None;
    if snapshot.cues.is_empty() || options.range.is_some() {
        let (model, path) = models::resolve(&store.root.join("models"), &options.asr_model)?;
        let vad = if model.family == "whisper" {
            Some(models::resolve(&store.root.join("models"), "silero-vad")?)
        } else {
            None
        };
        check_memory(&model)?;
        ensure!(
            matches!(model.family.as_str(), "whisper" | "nemotron"),
            "Select a supported recognition model"
        );
        let audio_duration = hound::WavReader::open(&audio)?.duration() as i64 / 16;
        let (range_start, range_end) = options.range.unwrap_or((0, project.duration_ms));
        let start = (range_start - project.audio_offset_ms).max(0);
        let end = (range_end - project.audio_offset_ms)
            .min(audio_duration)
            .max(start);
        let mut cues = Vec::new();
        let mut detected = project.source_language.clone();
        if model.id == "parakeet-ctc-1-1b" && detected == "auto" {
            detected = "en".into();
        }
        let mut offset = start;
        let total_span = (end - start).max(1) as f64;
        let multi_window = if model.family == "nemotron" {
            end - start > 60_000
        } else {
            end - start > 120_000
        };
        let mut pretranslator = ConcurrentTranslator::maybe_start(
            &store.root,
            &cache,
            &project,
            &model,
            options,
            &snapshot,
            job_id,
            multi_window,
            cancel,
        );
        // 60-second chunks batched up to 16 at a time share one native NVIDIA
        // model load and saturate GPU/CPU batching while keeping checkpoints bounded.
        if model.family == "nemotron" && offset < end {
            let stage_label = if model.id == "nemotron-3-5" {
                "Recognizing speech with Nemotron 3.5".to_owned()
            } else {
                format!("Recognizing speech with {}", model.name)
            };
            for (region_start, region_end, language) in
                nemotron::language_ranges(&snapshot, start, end)
            {
                let mut windows = Vec::new();
                let mut position = region_start;
                while position < region_end {
                    let length = (region_end - position).min(60_000);
                    let owned_end = if position + length == region_end {
                        position + length
                    } else {
                        position + length - 2000
                    };
                    let key = models::key(&(
                        "nemotron-asr-v4-offline",
                        &audio_key,
                        &model,
                        position,
                        length,
                        &language,
                    ))?;
                    let artifact = cache.join(format!("{key}.json"));
                    windows.push((position, length, owned_end, key, artifact));
                    position = owned_end;
                }
                let mut pending = Vec::new();
                for (idx, (_, _, _, key, _)) in windows.iter().enumerate() {
                    if store.checkpoint(&project.id, key)?.is_none() {
                        pending.push(idx);
                    }
                }
                let mut reconciled_until = 0usize;
                for batch_indices in pending.chunks(16) {
                    ensure!(!cancel.is_cancelled(), "Cancelled");
                    let first_pos = windows[batch_indices[0]].0;
                    let batch_span = batch_indices
                        .iter()
                        .map(|&i| windows[i].1)
                        .sum::<i64>()
                        .max(1) as f64;
                    progress(
                        "transcription",
                        (first_pos - start) as f64 / total_span,
                        &stage_label,
                    );
                    let wav_dir = cache.join(format!("nemo-wavs-{}", new_id()));
                    std::fs::create_dir_all(&wav_dir)?;
                    let mut items = Vec::with_capacity(batch_indices.len());
                    let extract_result = (|| -> Result<()> {
                        for (j, &idx) in batch_indices.iter().enumerate() {
                            let (pos, len, _, _, ref artifact) = windows[idx];
                            let wav = wav_dir.join(format!("w_{j:04}.wav"));
                            media::audio_window(&audio, &wav, pos, len)?;
                            items.push(nemotron::BatchItem {
                                audio: wav,
                                output: artifact.clone(),
                            });
                        }
                        Ok(())
                    })();
                    if let Err(err) = extract_result {
                        let _ = std::fs::remove_dir_all(&wav_dir);
                        return Err(err);
                    }
                    let batch_result = nemotron::run_batch(
                        &nemotron::BatchRequest {
                            items: &items,
                            model: &path,
                            model_id: &model.id,
                            language: &language,
                            device: &options.asr_device,
                            threads: options.threads,
                            stage_dir: &cache,
                        },
                        cancel,
                        &|_, frac, message| {
                            let overall =
                                ((first_pos - start) as f64 + frac * batch_span) / total_span;
                            progress("transcription", overall.clamp(0., 1.), message);
                        },
                    )
                    .await;
                    let _ = std::fs::remove_dir_all(&wav_dir);
                    batch_result?;
                    let mut ckpts: Vec<(&str, &Path)> = Vec::with_capacity(batch_indices.len());
                    for &idx in batch_indices {
                        let (_, len, _, ref key, ref artifact) = windows[idx];
                        let _ = nemotron::transcript(&std::fs::read(artifact)?, &language, len)?;
                        ckpts.push((key.as_str(), artifact.as_path()));
                    }
                    store.set_checkpoints(&project.id, &ckpts)?;
                    let last_idx = *batch_indices.last().unwrap();
                    for &(position, length, owned_end, _, ref artifact) in
                        &windows[reconciled_until..=last_idx]
                    {
                        let result =
                            nemotron::transcript(&std::fs::read(artifact)?, &language, length)?;
                        if detected == "auto" && !result.segments.is_empty() {
                            detected = result.language;
                        }
                        subtitles::reconcile(
                            &mut cues,
                            result.segments,
                            position + project.audio_offset_ms,
                            owned_end + project.audio_offset_ms,
                            range_end,
                        );
                    }
                    reconciled_until = last_idx + 1;
                    if let Some(pt) = pretranslator.as_mut() {
                        pt.feed(&cues, &detected);
                    }
                    let last_end = windows[last_idx].2;
                    store.job_progress(
                        job_id,
                        "transcription",
                        ((last_end - start) as f64 / total_span).min(1.),
                    )?;
                }
                for (position, length, owned_end, _, artifact) in
                    windows.into_iter().skip(reconciled_until)
                {
                    let result =
                        nemotron::transcript(&std::fs::read(&artifact)?, &language, length)?;
                    if detected == "auto" && !result.segments.is_empty() {
                        detected = result.language;
                    }
                    subtitles::reconcile(
                        &mut cues,
                        result.segments,
                        position + project.audio_offset_ms,
                        owned_end + project.audio_offset_ms,
                        range_end,
                    );
                }
            }
            offset = end;
        }
        if offset < end {
            for (region_start, region_end, language) in
                nemotron::language_ranges(&snapshot, start, end)
            {
                let mut position = region_start;
                while position < region_end {
                    ensure!(!cancel.is_cancelled(), "Cancelled");
                    let length = (region_end - position).min(120_000);
                    let owned_end = if position + length >= region_end {
                        region_end
                    } else {
                        position + 118_000
                    };
                    let key = models::key(&(
                        "asr-v9-word-highlights",
                        &audio_key,
                        &models::key(&model)?,
                        &models::key(&vad.as_ref().map(|(m, _)| m))?,
                        position,
                        length,
                        &language,
                    ))?;
                    let artifact = if let Some(saved) = store.checkpoint(&project.id, &key)? {
                        saved
                    } else {
                        let artifact = cache.join(format!("{key}.json"));
                        let request = JobRequest {
                            version: PROTOCOL_VERSION,
                            job_id: job_id.into(),
                            project_id: project.id.clone(),
                            revision: project.revision,
                            task: WorkerTask::Transcribe {
                                audio: audio.clone(),
                                offset_ms: Some(position),
                                duration_ms: Some(length),
                                model: path.clone(),
                                vad_model: vad
                                    .as_ref()
                                    .context("Whisper requires speech detection")?
                                    .1
                                    .clone(),
                                language: language.clone(),
                                device: Device::Cpu,
                                threads: options.threads,
                                output: artifact.clone(),
                            },
                        };
                        progress(
                            "transcription",
                            (position - start) as f64 / total_span,
                            "Recognizing speech",
                        );
                        infer(
                            &mut inference,
                            request,
                            &options.asr_device,
                            false,
                            cancel,
                            &|_, frac, message| {
                                let overall =
                                    ((position - start) as f64 + frac * length as f64) / total_span;
                                progress("transcription", overall.clamp(0., 1.), message);
                            },
                        )
                        .await?;
                        store.set_checkpoint(&project.id, &key, &artifact)?;
                        artifact
                    };
                    let mut result: RawTranscript =
                        serde_json::from_slice(&std::fs::read(artifact)?)?;
                    if language != "auto" {
                        for cue in &mut result.segments {
                            cue.source_language = Some(language.clone());
                        }
                    }
                    if detected == "auto" && !result.segments.is_empty() {
                        detected = result.language;
                    }
                    let base = position + project.audio_offset_ms;
                    let owned_abs = if position + length >= end {
                        range_end
                    } else {
                        owned_end + project.audio_offset_ms
                    };
                    subtitles::reconcile(&mut cues, result.segments, base, owned_abs, range_end);
                    if let Some(pt) = pretranslator.as_mut() {
                        pt.feed(&cues, &detected);
                    }
                    position = owned_end;
                    store.job_progress(
                        job_id,
                        "transcription",
                        ((position - start) as f64 / total_span).min(1.),
                    )?;
                }
            }
        }
        if let Some(pt) = pretranslator {
            // Stop feeding new work once ASR finishes so the trailing window runs
            // in Stage 3 with full CPU thread budget and live translation progress.
            let (completed, client) = pt.finish().await;
            if !completed.is_empty() {
                let ckpts: Vec<(&str, &Path)> = completed
                    .iter()
                    .map(|(k, p)| (k.as_str(), p.as_path()))
                    .collect();
                store.set_checkpoints(&project.id, &ckpts)?;
            }
            pretranslator_client = client;
        }
        if options.range.is_some() {
            let prior_cues = snapshot.cues.clone();
            let removed: Vec<_> = snapshot
                .cues
                .iter()
                .filter(|c| c.end_ms > range_start && c.start_ms < range_end)
                .map(|c| c.id.clone())
                .collect();
            for replacement in &mut cues {
                if let Some(old) = prior_cues
                    .iter()
                    .filter(|c| {
                        c.speakers_edited
                            && c.end_ms > replacement.start_ms
                            && c.start_ms < replacement.end_ms
                    })
                    .max_by_key(|c| {
                        c.end_ms.min(replacement.end_ms) - c.start_ms.max(replacement.start_ms)
                    })
                {
                    replacement.speaker_ids = old.speaker_ids.clone();
                    replacement.speakers_edited = true;
                }
            }
            snapshot.cues.retain(|c| !removed.contains(&c.id));
            for track in &mut snapshot.tracks {
                let manual: Vec<_> = track
                    .cues
                    .iter()
                    .filter(|t| t.edited && removed.contains(&t.cue_id))
                    .cloned()
                    .collect();
                track.cues.retain(|t| !removed.contains(&t.cue_id));
                for mut translation in manual {
                    let old = prior_cues
                        .iter()
                        .find(|c| c.id == translation.cue_id)
                        .unwrap();
                    if let Some(replacement) = cues
                        .iter()
                        .filter(|c| c.end_ms > old.start_ms && c.start_ms < old.end_ms)
                        .max_by_key(|c| c.end_ms.min(old.end_ms) - c.start_ms.max(old.start_ms))
                    {
                        translation.cue_id = replacement.id.clone();
                        translation.stale = true;
                        if let Some(existing) = track
                            .cues
                            .iter_mut()
                            .find(|t| t.cue_id == translation.cue_id)
                        {
                            existing.text.push('\n');
                            existing.text.push_str(&translation.text);
                            existing.stale = true;
                            existing.edited = true;
                        } else {
                            track.cues.push(translation);
                        }
                    }
                }
            }
            // Retain a review artifact containing prior manual edits, never overwrite it.
            models::write_json(
                &cache.join(format!("before-reprocess-{}.json", new_id())),
                &store.load(&project.id)?,
            )?;
            snapshot.cues.extend(cues);
            snapshot.cues.sort_by_key(|c| c.start_ms);
        } else {
            snapshot.cues = cues;
        }
        if detected != "auto" {
            snapshot.project.source_language = detected;
        }
        snapshot.project.status = "transcribed".into();
        snapshot.project.updated_at = now();
        store.save(&snapshot, Some(project.revision))?;
        store.clear_edit_history(&project.id)?;
    }
    progress(
        "segmentation",
        1.,
        "Subtitle timing and line breaks prepared",
    );
    inference.stop().await;
    if options.diarize {
        if let Some(mut pt_client) = pretranslator_client.take() {
            pt_client.stop().await;
        }
        let (model, path) = models::resolve(&store.root.join("models"), "nemotron-3-diarization")?;
        let key = models::key(&("nemotron-diar-v1", &audio_key, &model))?;
        if snapshot
            .speaker_analysis
            .as_ref()
            .is_none_or(|a| a.cache_key != key)
        {
            let artifact = cache.join(format!("{key}.json"));
            if store.checkpoint(&project.id, &key)?.is_none() {
                progress("diarization", 0., "Loading Nemotron 3 speaker detection");
                nemotron::run(
                    &nemotron::Request {
                        audio: &audio,
                        model: &path,
                        model_id: "nemotron-3-diarization",
                        output: &artifact,
                        language: "auto",
                        diarize: true,
                        device: &options.asr_device,
                        threads: options.threads,
                    },
                    cancel,
                    progress,
                )
                .await?;
                let _ = nemotron::analysis(
                    &std::fs::read(&artifact)?,
                    project.audio_offset_ms,
                    project.duration_ms,
                    key.clone(),
                )?;
                store.set_checkpoint(&project.id, &key, &artifact)?;
            }
            // A changed media fingerprint must never silently attach old names to
            // a different person. Relinking invalidates the analysis separately.
            snapshot.speaker_analysis = Some(nemotron::analysis(
                &std::fs::read(artifact)?,
                project.audio_offset_ms,
                project.duration_ms,
                key,
            )?);
        }
    }
    nemotron::assign_speakers(&mut snapshot);
    store.save(&snapshot, Some(project.revision))?;
    if !needs_translation(&snapshot) && !snapshot.cues.is_empty() {
        for language in snapshot.project.target_languages.clone() {
            if !snapshot.tracks.iter().any(|t| t.language == language) {
                snapshot.tracks.push(TranslationTrack {
                    language: language.clone(),
                    cues: vec![],
                });
            }
            let track = snapshot
                .tracks
                .iter()
                .find(|t| t.language == language)
                .unwrap();
            let source_cues: Vec<Cue> = snapshot
                .cues
                .iter()
                .filter(|c| {
                    !track
                        .cues
                        .iter()
                        .any(|t| t.cue_id == c.id && (!t.stale || t.edited))
                })
                .cloned()
                .collect();
            if source_cues.is_empty() {
                continue;
            }
            let texts = source_cues.iter().map(|c| c.source_text.clone()).collect();
            commit_translation(
                store,
                &mut snapshot,
                &source_cues,
                &language,
                "source-copy",
                texts,
            )?;
        }
    }
    if needs_translation(&snapshot) && !snapshot.cues.is_empty() {
        if let Some(warm_client) = pretranslator_client.take() {
            inference = warm_client;
        }
        let (model, path) =
            models::resolve(&store.root.join("models"), &options.translation_model)?;
        check_memory(&model)?;
        ensure!(
            matches!(model.family.as_str(), "m2m100" | "nllb" | "madlad"),
            "Select a translation model"
        );
        let groups = subtitles::translation_groups(&snapshot.cues);
        for language in snapshot.project.target_languages.clone() {
            if !model.languages.is_empty() {
                ensure!(
                    model.languages.contains(&language),
                    "Translation model does not support {language}"
                );
            }
            if !snapshot.tracks.iter().any(|t| t.language == language) {
                snapshot.tracks.push(TranslationTrack {
                    language: language.clone(),
                    cues: vec![],
                });
            }
            // Resolve completed/pre-translated groups in bulk, then batch unfinished work.
            let mut pending = Vec::new();
            let mut cached_hits: Vec<(Vec<Cue>, Vec<String>)> = Vec::new();
            let mut source_copies: Vec<(Vec<Cue>, Vec<String>)> = Vec::new();
            for indices in &groups {
                ensure!(!cancel.is_cancelled(), "Cancelled");
                let group: Vec<Cue> = indices.iter().map(|i| snapshot.cues[*i].clone()).collect();
                let track = snapshot
                    .tracks
                    .iter()
                    .find(|t| t.language == language)
                    .unwrap();
                if group.iter().all(|c| {
                    track
                        .cues
                        .iter()
                        .any(|t| t.cue_id == c.id && (!t.stale || t.edited))
                }) {
                    continue;
                }
                let source = group[0]
                    .source_language
                    .clone()
                    .unwrap_or(snapshot.project.source_language.clone());
                ensure!(
                    source != "auto",
                    "Source language is undetermined; choose a spoken language"
                );
                if source == language {
                    let texts = group.iter().map(|c| c.source_text.clone()).collect();
                    source_copies.push((group, texts));
                    continue;
                }
                ensure!(
                    model.languages.is_empty() || model.languages.contains(&source),
                    "Translation model does not support {source}"
                );
                let text = group
                    .iter()
                    .map(|c| c.source_text.replace('\n', " "))
                    .collect::<Vec<_>>()
                    .join(" ");
                let key = models::key(&(
                    "translation-v2-beam-norepeat",
                    &models::key(&model)?,
                    &source,
                    &language,
                    &text,
                ))?;
                if let Some(saved) = store.checkpoint(&project.id, &key)? {
                    let translated: Vec<String> = serde_json::from_slice(&std::fs::read(saved)?)?;
                    ensure!(translated.len() == 1, "Invalid translation result count");
                    let texts = subtitles::distribute_translation(
                        &translated[0],
                        &group.iter().collect::<Vec<_>>(),
                    );
                    cached_hits.push((group, texts));
                } else {
                    pending.push((source, text, key, group));
                }
            }
            if !source_copies.is_empty() {
                let batch_refs: Vec<(&[Cue], Vec<String>)> = source_copies
                    .iter()
                    .map(|(g, t)| (g.as_slice(), t.clone()))
                    .collect();
                commit_translation_batch(
                    store,
                    &mut snapshot,
                    &batch_refs,
                    &language,
                    "source-copy",
                )?;
            }
            if !cached_hits.is_empty() {
                let batch_refs: Vec<(&[Cue], Vec<String>)> = cached_hits
                    .iter()
                    .map(|(g, t)| (g.as_slice(), t.clone()))
                    .collect();
                commit_translation_batch(store, &mut snapshot, &batch_refs, &language, &model.id)?;
            }
            // Similar-length inputs reduce padding; never mix source languages.
            pending.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.len().cmp(&b.1.len())));
            let batch_size = std::env::var("SUBSGEN_TRANSLATION_BATCH")
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(32)
                .clamp(1, 32);
            let mut cursor = 0;
            while cursor < pending.len() {
                ensure!(!cancel.is_cancelled(), "Cancelled");
                let count = pending[cursor..]
                    .iter()
                    .take(batch_size)
                    .take_while(|item| item.0 == pending[cursor].0)
                    .count();
                let batch = &pending[cursor..cursor + count];
                let artifact = cache.join("translation-batch.json");
                let request = JobRequest {
                    version: PROTOCOL_VERSION,
                    job_id: job_id.into(),
                    project_id: project.id.clone(),
                    revision: project.revision,
                    task: WorkerTask::Translate {
                        model: path.clone(),
                        family: model.family.clone(),
                        source_language: batch[0].0.clone(),
                        target_language: language.clone(),
                        texts: batch.iter().map(|i| i.1.clone()).collect(),
                        device: Device::Cpu,
                        threads: options.threads,
                        output: artifact.clone(),
                    },
                };
                progress(
                    "translation",
                    cursor as f64 / pending.len().max(1) as f64,
                    &format!("Translating {} groups to {language}", batch.len()),
                );
                infer(
                    &mut inference,
                    request,
                    &options.translation_device,
                    true,
                    cancel,
                    progress,
                )
                .await?;
                let translated: Vec<String> = serde_json::from_slice(&std::fs::read(&artifact)?)?;
                ensure!(
                    translated.len() == batch.len(),
                    "Invalid translation result count"
                );
                let mut saved_paths: Vec<(String, PathBuf)> = Vec::with_capacity(batch.len());
                let mut group_texts: Vec<(&[Cue], Vec<String>)> = Vec::with_capacity(batch.len());
                for ((_, _, key, group), text) in batch.iter().zip(translated) {
                    let saved = cache.join(format!("{key}.json"));
                    models::write_json_cache(&saved, &vec![text.clone()])?;
                    saved_paths.push((key.clone(), saved));
                    let texts =
                        subtitles::distribute_translation(&text, &group.iter().collect::<Vec<_>>());
                    group_texts.push((group.as_slice(), texts));
                }
                let ckpts: Vec<(&str, &Path)> = saved_paths
                    .iter()
                    .map(|(k, p)| (k.as_str(), p.as_path()))
                    .collect();
                store.set_checkpoints(&project.id, &ckpts)?;
                commit_translation_batch(store, &mut snapshot, &group_texts, &language, &model.id)?;
                cursor += count;
                store.job_progress(
                    job_id,
                    "translation",
                    cursor as f64 / pending.len().max(1) as f64,
                )?;
            }
        }
    }
    snapshot.project.status = if snapshot.cues.is_empty() {
        "no_speech"
    } else {
        "ready"
    }
    .into();
    snapshot.project.updated_at = now();
    if let Some(mut pt_client) = pretranslator_client.take() {
        pt_client.stop().await;
    }
    inference.stop().await;
    store.save(&snapshot, Some(project.revision))?;
    progress(
        "complete",
        1.,
        if snapshot.cues.is_empty() {
            "No speech detected"
        } else {
            "Ready to review"
        },
    );
    Ok(snapshot)
}

fn commit_translation(
    store: &mut Store,
    snapshot: &mut ProjectSnapshot,
    group: &[Cue],
    language: &str,
    model: &str,
    texts: Vec<String>,
) -> Result<()> {
    commit_translation_batch(store, snapshot, &[(group, texts)], language, model)
}

fn commit_translation_batch(
    store: &mut Store,
    snapshot: &mut ProjectSnapshot,
    groups: &[(&[Cue], Vec<String>)],
    language: &str,
    model: &str,
) -> Result<()> {
    let track = snapshot
        .tracks
        .iter_mut()
        .find(|t| t.language == language)
        .context("Missing translation track")?;
    let mut updates = Vec::new();
    for (group, texts) in groups {
        ensure!(texts.len() == group.len(), "Translation cue count mismatch");
        for (cue, text) in group.iter().zip(texts) {
            if track.cues.iter().any(|t| t.cue_id == cue.id && t.edited) {
                continue;
            }
            track.cues.retain(|t| t.cue_id != cue.id);
            let translation = Translation {
                cue_id: cue.id.clone(),
                text: text.clone(),
                model_id: model.into(),
                source_revision: snapshot.project.revision,
                edited: false,
                stale: false,
            };
            track.cues.push(translation.clone());
            updates.push(translation);
        }
    }
    snapshot.project.updated_at = now();
    store.save_translations(&snapshot.project, language, &updates)
}
