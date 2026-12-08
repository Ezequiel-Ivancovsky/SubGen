#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, state)]
        type Backend = super::BackendRust;
        #[qinvokable]
        fn dispatch(self: Pin<&mut Backend>, request: &QString);
        #[qinvokable]
        fn poll(self: Pin<&mut Backend>);
    }
}
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    pin::Pin,
    sync::mpsc::{self, Receiver, SyncSender},
};
use subsgen_core::{media, models, pipeline, subtitles, *};
use tokio_util::sync::CancellationToken;

pub struct BackendRust {
    state: QString,
    root: PathBuf,
    tx: SyncSender<Value>,
    rx: Receiver<Value>,
    cancel: CancellationToken,
    busy: bool,
    worker_thread: Option<std::thread::JoinHandle<()>>,
    view: Value,
}
impl Drop for BackendRust {
    fn drop(&mut self) {
        self.cancel.cancel();
        subsgen_core::terminate_all_children();
        if let Some(handle) = self.worker_thread.take() {
            let _ = handle.join();
        }
        subsgen_core::terminate_all_children();
    }
}
impl Default for BackendRust {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel(64);
        let root = Store::default_root().unwrap_or_else(|_| PathBuf::from(".subsgen"));
        let view = json!({"history":[],"snapshot":null,"models":[],"models_total_bytes":0,"subtitle_streams":[],"onboarding_dismissed":false,"busy":false,"progress":0,"stage":"","message":"Ready","error":"","waveform":[],"probe":null,"manifest":null,"capabilities":null});
        let mut result = Self {
            state: QString::from(view.to_string()),
            root,
            tx,
            rx,
            cancel: CancellationToken::new(),
            busy: false,
            worker_thread: None,
            view,
        };
        let settings = std::fs::read(result.root.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<ProcessingOptions>(&b).ok())
            .unwrap_or_default();
        result.view["settings"] = json!(settings);
        let onboarding_dismissed = std::fs::read(result.root.join("onboarding.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<bool>(&b).ok())
            .unwrap_or(false);
        result.view["onboarding_dismissed"] = json!(onboarding_dismissed);
        match Store::open(&result.root) {
            Ok(store) => {
                let _ = store.recover_jobs();
                let projects = store.list("").unwrap_or_default();
                result.view["history"] = history_values(&store, "").unwrap_or(json!([]));
                let (models_json, total_bytes) = models_values(&result.root);
                result.view["models"] = models_json;
                result.view["models_total_bytes"] = json!(total_bytes);
                // Lazily generate v2 non-black posters in the background for older projects
                // without marking the UI busy.
                let missing: Vec<Project> = projects
                    .into_iter()
                    .filter(|p| {
                        let v2 = result.root.join("cache").join(&p.id).join("poster-v2.jpg");
                        !v2.metadata().is_ok_and(|m| m.len() > 0) && p.media_path.is_file()
                    })
                    .take(12)
                    .collect();
                if !missing.is_empty() {
                    let bg_root = result.root.clone();
                    let bg_tx = result.tx.clone();
                    std::thread::spawn(move || {
                        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                        {
                            let cancel = CancellationToken::new();
                            let mut changed = false;
                            for p in missing {
                                let dir = bg_root.join("cache").join(&p.id);
                                if std::fs::create_dir_all(&dir).is_ok()
                                    && rt
                                        .block_on(media::poster(
                                            &p,
                                            &dir.join("poster-v2.jpg"),
                                            &cancel,
                                        ))
                                        .is_ok()
                                {
                                    changed = true;
                                }
                            }
                            if changed {
                                if let Ok(store) = Store::open(&bg_root) {
                                    if let Ok(history) = history_values(&store, "") {
                                        let _ = bg_tx.try_send(json!({"history": history}));
                                    }
                                }
                            }
                        }
                    });
                }
            }
            Err(error) => result.view["error"] = json!(error.to_string()),
        }
        result.state = QString::from(result.view.to_string());
        result
    }
}
fn models_values(root: &std::path::Path) -> (Value, u64) {
    let models_dir = root.join("models");
    let installed = models::installed(&models_dir).unwrap_or_default();
    let mut total_bytes = 0u64;
    let items: Vec<Value> = installed
        .into_iter()
        .map(|m| {
            let bytes = models::disk_usage(&models_dir, &m.id);
            total_bytes = total_bytes.saturating_add(bytes);
            let mut v = json!(m);
            v["disk_bytes"] = json!(bytes);
            v
        })
        .collect();
    (json!(items), total_bytes)
}
async fn fetch_preset_manifest(preset: &str) -> anyhow::Result<models::ModelDescriptor> {
    if matches!(preset, "m2m100" | "nllb" | "madlad") {
        models::translation_manifest(preset).await
    } else if matches!(
        preset,
        "nemotron" | "parakeet-tdt" | "parakeet-ctc" | "diarization"
    ) {
        models::nemotron_manifest(preset)
    } else {
        models::whisper_manifest(preset).await
    }
}
fn unique_export_path(dir: &std::path::Path, title: &str, lang: &str, ext: &str) -> PathBuf {
    let safe: String = title
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    let stem = if safe.is_empty() { "subtitles" } else { &safe };
    let lang_tag = if lang.is_empty() || lang == "auto" {
        "source"
    } else {
        lang
    };
    let candidate = dir.join(format!("{stem}.{lang_tag}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }
    for n in 2..=999 {
        let next = dir.join(format!("{stem}.{lang_tag}-{n}.{ext}"));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{stem}.{lang_tag}-{}.{ext}", new_id()))
}
fn path(v: &Value) -> anyhow::Result<PathBuf> {
    let s = v.as_str().unwrap_or("");
    if s.starts_with("file:") {
        url::Url::parse(s)?
            .to_file_path()
            .map_err(|_| anyhow::anyhow!("Invalid local file URL"))
    } else {
        Ok(s.into())
    }
}
fn history_values(store: &Store, search: &str) -> anyhow::Result<Value> {
    Ok(json!(store
        .list(search)?
        .into_iter()
        .map(|p| {
            let cache_dir = store.root.join("cache").join(&p.id);
            let poster = {
                let v2 = cache_dir.join("poster-v2.jpg");
                if v2.metadata().is_ok_and(|m| m.len() > 0) {
                    v2
                } else {
                    cache_dir.join("poster.jpg")
                }
            };
            let mut value = json!(p);
            value["poster_url"] = json!(match poster.metadata() {
                Ok(meta) if meta.len() > 0 => {
                    let version = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_millis())
                        .unwrap_or(0);
                    url::Url::from_file_path(&poster)
                        .map(|u| format!("{u}?v={version}"))
                        .unwrap_or_default()
                }
                _ => String::new(),
            });
            value
        })
        .collect::<Vec<_>>()))
}
fn snapshot_value(store: &Store, s: ProjectSnapshot) -> Value {
    let media_state = match MediaFingerprint::read(&s.project.media_path) {
        Ok(f) if f == s.project.media_fingerprint => "available",
        Ok(_) => "changed",
        Err(_) => "missing",
    };
    let media_url = url::Url::from_file_path(&s.project.media_path)
        .map(|u| u.to_string())
        .unwrap_or_default();
    let output_folder_url = url::Url::from_directory_path(&s.project.output_folder)
        .or_else(|_| url::Url::from_file_path(&s.project.output_folder))
        .map(|u| u.to_string())
        .unwrap_or_default();
    let waveform = store
        .cache(&s.project.id)
        .ok()
        .and_then(|p| std::fs::read(p.join("waveform.json")).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .unwrap_or(json!([]));
    json!({"snapshot":s,"media_state":media_state,"media_url":media_url,"output_folder_url":output_folder_url,"waveform":waveform})
}
impl ffi::Backend {
    pub fn poll(mut self: Pin<&mut Self>) {
        let mut updated = false;
        while let Ok(event) = self.rust().rx.try_recv() {
            updated = true;
            if let Some(object) = event.as_object() {
                for (key, value) in object {
                    self.as_mut().rust_mut().view[key] = value.clone();
                }
            }
            if event["busy"] == false {
                self.as_mut().rust_mut().busy = false;
            }
        }
        if !updated {
            return;
        }
        let state = QString::from(self.rust().view.to_string());
        if self.state() != &state {
            self.set_state(state);
        }
    }
    pub fn dispatch(mut self: Pin<&mut Self>, request: &QString) {
        let request: Value = match serde_json::from_str(&request.to_string()) {
            Ok(v) => v,
            Err(_) => return,
        };
        if request["action"] == "cancel" {
            self.rust().cancel.cancel();
            return;
        }
        if self.rust().busy {
            self.as_mut().rust_mut().view["error"] =
                json!("Wait for the current operation or cancel it first.");
            let state = QString::from(self.rust().view.to_string());
            self.set_state(state);
            return;
        }
        if request["action"] == "dismiss_onboarding" {
            let _ = models::write_json(&self.rust().root.join("onboarding.json"), &true);
            self.as_mut().rust_mut().view["onboarding_dismissed"] = json!(true);
            let state = QString::from(self.rust().view.to_string());
            self.as_mut().set_state(state);
            return;
        }
        // Fast local cue edits run silently without toggling `busy`, so typing
        // in the subtitle editor never locks controls, steals focus, or flashes progress.
        if matches!(
            request["action"].as_str(),
            Some(
                "edit"
                    | "split_cue"
                    | "merge_cues"
                    | "insert_cue"
                    | "delete_cue"
                    | "shift_cues"
                    | "find_replace"
            )
        ) {
            let root = self.rust().root.clone();
            let outcome: anyhow::Result<Value> = (|| {
                use anyhow::Context;
                let mut store = Store::open(&root)?;
                let id = request["project"].as_str().unwrap_or("");
                let action = request["action"].as_str().unwrap_or("");
                let (snapshot, message, select_cue_id): (ProjectSnapshot, String, Option<String>) =
                    match action {
                        "edit" => {
                            let mut cue: Cue = serde_json::from_value(request["cue"].clone())?;
                            subtitles::annotate(&mut cue);
                            let language = request["language"].as_str().filter(|s| *s != "source");
                            let snap = store.edit_cue(
                                id,
                                cue,
                                language,
                                request["translation"].as_str(),
                            )?;
                            (snap, "Saved".into(), None)
                        }
                        "split_cue" => {
                            let cue_id = request["cue_id"].as_str().context("Missing cue_id")?;
                            let split_ms = request["split_ms"].as_i64();
                            let (snap, second_id) = store.split_cue(id, cue_id, split_ms)?;
                            (snap, "Cue split".into(), Some(second_id))
                        }
                        "merge_cues" => {
                            let cue_id = request["cue_id"].as_str().context("Missing cue_id")?;
                            let snap = store.merge_cues(id, cue_id)?;
                            (snap, "Cues merged".into(), Some(cue_id.to_string()))
                        }
                        "insert_cue" => {
                            let start_ms = request["start_ms"].as_i64().unwrap_or(0);
                            let end_ms = request["end_ms"].as_i64().unwrap_or(start_ms + 2000);
                            let text = request["text"].as_str().unwrap_or("");
                            let (snap, new_id) = store.insert_cue(id, start_ms, end_ms, text)?;
                            (snap, "Subtitle cue added".into(), Some(new_id))
                        }
                        "delete_cue" => {
                            let cue_id = request["cue_id"].as_str().context("Missing cue_id")?;
                            let snap = store.delete_cue(id, cue_id)?;
                            (snap, "Cue deleted".into(), None)
                        }
                        "shift_cues" => {
                            let delta_ms = request["delta_ms"].as_i64().unwrap_or(0);
                            let from_ms = request["from_ms"].as_i64();
                            let (snap, count) = store.shift_cues(id, delta_ms, from_ms)?;
                            let msg = if count == 0 {
                                "No cues matched shift range".into()
                            } else {
                                format!("Shifted {count} cue(s) by {delta_ms:+} ms")
                            };
                            (snap, msg, None)
                        }
                        "find_replace" => {
                            let find = request["find"].as_str().unwrap_or("");
                            let replace = request["replace"].as_str().unwrap_or("");
                            let language = request["language"].as_str();
                            let case_sensitive =
                                request["case_sensitive"].as_bool().unwrap_or(false);
                            let (snap, count) =
                                store.find_replace(id, find, replace, language, case_sensitive)?;
                            let msg = if count == 0 {
                                format!("No matches found for \"{find}\"")
                            } else {
                                format!("Replaced {count} occurrence(s)")
                            };
                            (snap, msg, None)
                        }
                        _ => unreachable!(),
                    };
                let mut result = json!({
                    "snapshot": snapshot,
                    "error": "",
                    "message": message,
                });
                if let Some(cid) = select_cue_id {
                    result["select_cue_id"] = json!(cid);
                }
                if let Ok(history) =
                    history_values(&store, request["search"].as_str().unwrap_or(""))
                {
                    result["history"] = history;
                }
                Ok(result)
            })();
            match outcome {
                Ok(value) => {
                    if let Some(object) = value.as_object() {
                        for (key, val) in object {
                            self.as_mut().rust_mut().view[key] = val.clone();
                        }
                    }
                }
                Err(e) => {
                    self.as_mut().rust_mut().view["error"] = json!(e.to_string());
                    self.as_mut().rust_mut().view["message"] = json!("Could not apply edit");
                }
            }
            let state = QString::from(self.rust().view.to_string());
            if self.state() != &state {
                self.as_mut().set_state(state);
            }
            return;
        }
        let root = self.rust().root.clone();
        let tx = self.rust().tx.clone();
        let cancel = CancellationToken::new();
        self.as_mut().rust_mut().cancel = cancel.clone();
        self.as_mut().rust_mut().busy = true;
        self.as_mut().rust_mut().view["busy"] = json!(true);
        self.as_mut().rust_mut().view["error"] = json!("");
        let state = QString::from(self.rust().view.to_string());
        self.as_mut().set_state(state);
        if let Some(previous) = self.as_mut().rust_mut().worker_thread.take() {
            let _ = previous.join();
        }
        let handle = std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(anyhow::Error::from)
                .and_then(|rt| rt.block_on(handle(&root, &request, &cancel, &tx)));
            let event = match result {
                Ok(mut value) => {
                    value["busy"] = json!(false);
                    value
                }
                Err(e) => {
                    json!({"busy":false,"error":e.to_string(),"message":if cancel.is_cancelled(){"Cancelled; completed stages retained"}else{"Operation failed"}})
                }
            };
            let _ = tx.send(event);
        });
        self.as_mut().rust_mut().worker_thread = Some(handle);
    }
}
async fn handle(
    root: &std::path::Path,
    request: &Value,
    cancel: &CancellationToken,
    tx: &SyncSender<Value>,
) -> anyhow::Result<Value> {
    use anyhow::Context;
    let mut store = Store::open(root)?;
    let id = request["project"].as_str().unwrap_or("");
    let action = request["action"].as_str().unwrap_or("");
    let mut result = json!({});
    match action {
        "history" => {}
        "settings" => {
            let mut preferences: ProcessingOptions =
                serde_json::from_value(request["options"].clone())?;
            anyhow::ensure!(
                (1..=256).contains(&preferences.threads),
                "Invalid thread budget"
            );
            preferences.range = None;
            models::write_json(&root.join("settings.json"), &preferences)?;
            if !id.is_empty() && request.get("targets").is_some_and(|v| v.is_string()) {
                let mut s = store.load(id)?;
                let targets: Vec<String> = request["targets"]
                    .as_str()
                    .unwrap_or("")
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect();
                for target in &targets {
                    validate_language(target)?;
                }
                if s.project.target_languages != targets {
                    let revision = s.project.revision;
                    s.project.target_languages = targets;
                    s.project.revision += 1;
                    s.project.updated_at = now();
                    store.save(&s, Some(revision))?;
                    store.clear_edit_history(id)?;
                    result = snapshot_value(&store, s);
                }
            }
            result["settings"] = json!(preferences);
            result["message"] = json!("Processing preferences saved");
        }
        "probe" => {
            result["probe"] = json!({"path":request["path"],"info":media::probe(&path(&request["path"] )?,cancel).await?});
        }
        "import" => {
            let targets = request["targets"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            let output = if request["output"].as_str().unwrap_or("").is_empty() {
                None
            } else {
                Some(path(&request["output"])?)
            };
            let snapshot = media::import(
                &mut store,
                &path(&request["path"])?,
                request["source"].as_str().unwrap_or("auto"),
                targets,
                request["stream"].as_u64().map(|v| v as u32),
                output,
                cancel,
            )
            .await?;
            result = snapshot_value(&store, snapshot);
            result["probe"] = Value::Null;
            result["message"] = json!("Video imported. Choose Process to generate subtitles.");
        }
        "open" => {
            let snapshot = store.load(id)?;
            if let Ok(cache) = store.cache(&snapshot.project.id) {
                let poster = cache.join("poster-v2.jpg");
                if !poster.metadata().is_ok_and(|m| m.len() > 0)
                    && snapshot.project.media_path.is_file()
                {
                    let _ = media::poster(&snapshot.project, &poster, cancel).await;
                }
            }
            result = snapshot_value(&store, snapshot);
        }
        "process" => {
            let options: ProcessingOptions = serde_json::from_value(request["options"].clone())?;
            let report = pipeline::preflight(root, &store.load(id)?, &options);
            if !report.ready() {
                return Ok(
                    json!({"preflight":report,"preflight_id":new_id(),"message":"Processing has not started. Check the required models and languages."}),
                );
            }
            let mut preferences = options.clone();
            preferences.range = None;
            models::write_json(&root.join("settings.json"), &preferences)?;
            let snapshot = pipeline::process(
                root,
                id,
                options,
                cancel.clone(),
                &|stage, fraction, message| {
                    let _ =
                        tx.try_send(json!({"stage":stage,"progress":fraction,"message":message}));
                },
            )
            .await?;
            result = snapshot_value(&store, snapshot);
            result["settings"] = json!(preferences);
            result["message"] = json!("Processing complete. Review your subtitles.");
        }
        "edit" => {
            let mut cue: Cue = serde_json::from_value(request["cue"].clone())?;
            subtitles::annotate(&mut cue);
            let language = request["language"].as_str().filter(|s| *s != "source");
            let snapshot = store.edit_cue(id, cue, language, request["translation"].as_str())?;
            result = snapshot_value(&store, snapshot);
            result["message"] = json!("Saved");
        }
        "rename_speaker" => {
            let snapshot = store.rename_speaker(
                id,
                request["speaker"].as_str().context("Missing speaker")?,
                request["label"].as_str().context("Missing name")?,
            )?;
            result = snapshot_value(&store, snapshot);
            result["message"] = json!("Speaker name saved");
        }
        "set_speaker_color" => {
            let snapshot = store.set_speaker_color(
                id,
                request["speaker"].as_str().context("Missing speaker")?,
                request["color"].as_str(),
            )?;
            result = snapshot_value(&store, snapshot);
            result["message"] = json!("Speaker color saved");
        }
        "undo" | "redo" => {
            let snapshot = store.undo_redo(id, action == "redo")?;
            result = snapshot_value(&store, snapshot);
        }
        "targets" => {
            let mut s = store.load(id)?;
            let revision = s.project.revision;
            let targets: Vec<String> = request["targets"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            for target in &targets {
                validate_language(target)?;
            }
            s.project.target_languages = targets;
            s.project.revision += 1;
            s.project.updated_at = now();
            store.save(&s, Some(revision))?;
            store.clear_edit_history(id)?;
            result = snapshot_value(&store, s);
        }
        "export" => {
            let snapshot = store.load(id)?;
            let output = path(&request["path"])?;
            let style: ExportStyle = serde_json::from_value(request["style"].clone())?;
            let format = output
                .extension()
                .and_then(|s| s.to_str())
                .context("Use a .srt, .vtt, or .ass filename")?;
            let cues = subtitles::track_subtitles(
                &snapshot,
                request["language"].as_str().unwrap_or("source"),
                style.bilingual,
            )?;
            subtitles::export_verified(&output, &cues, format, &style)?;
            store.record_export(id, &output, &serde_json::to_string(&style)?)?;
            result["message"] = json!(format!("Exported and verified {}", output.display()));
        }
        "mux_video" => {
            let snapshot = store.load(id)?;
            let output = path(&request["path"])?;
            let style: ExportStyle = serde_json::from_value(request["style"].clone())?;
            let lang_req = request["language"].as_str().unwrap_or("source");
            let cues = subtitles::track_subtitles(&snapshot, lang_req, style.bilingual)?;
            let effective_lang = if lang_req == "source" {
                snapshot.project.source_language.as_str()
            } else {
                lang_req
            };
            let out_ext = output
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let sub_fmt = if out_ext == "mkv"
                && (style.bilingual
                    || request["format"].as_str() == Some("ass")
                    || cues.iter().any(|c| c.color.is_some()))
            {
                "ass"
            } else {
                "srt"
            };
            let tmp_sub = store.cache(id)?.join(format!("mux-{}.{sub_fmt}", new_id()));
            std::fs::write(&tmp_sub, subtitles::serialize(&cues, sub_fmt, &style)?)?;
            let _ = tx.try_send(json!({
                "stage": "mux",
                "progress": 0.4,
                "message": format!(
                    "Muxing soft-subtitle track into {}…",
                    output.file_name().and_then(|n| n.to_str()).unwrap_or("video")
                )
            }));
            let track_title = request["title"].as_str().unwrap_or(effective_lang);
            let mux_res = media::mux_subtitles(
                &snapshot.project.media_path,
                &tmp_sub,
                &output,
                effective_lang,
                track_title,
                sub_fmt,
                cancel,
            )
            .await;
            let _ = std::fs::remove_file(&tmp_sub);
            mux_res?;
            store.record_export(id, &output, &serde_json::to_string(&style)?)?;
            result["message"] = json!(format!(
                "Muxed soft-subtitle track into {}",
                output.display()
            ));
        }
        "batch_import" => {
            let paths: Vec<PathBuf> = request["paths"]
                .as_array()
                .context("Select one or more video files")?
                .iter()
                .map(path)
                .collect::<anyhow::Result<Vec<_>>>()?;
            anyhow::ensure!(!paths.is_empty(), "Select one or more video files");
            let source = request["source"].as_str().unwrap_or("auto");
            let targets: Vec<String> = request["targets"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            let total = paths.len();
            let mut imported_ids = Vec::with_capacity(total);
            for (idx, p) in paths.iter().enumerate() {
                anyhow::ensure!(!cancel.is_cancelled(), "Cancelled");
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("video");
                let _ = tx.try_send(json!({
                    "stage": "import",
                    "progress": idx as f64 / total as f64,
                    "message": format!("Importing {fname} ({}/{total})…", idx + 1)
                }));
                let snap =
                    media::import(&mut store, p, source, targets.clone(), None, None, cancel)
                        .await?;
                imported_ids.push(snap.project.id);
            }
            result["imported_ids"] = json!(imported_ids);
            result["message"] = json!(format!(
                "Imported {} video(s) into library",
                imported_ids.len()
            ));
        }
        "batch_process" => {
            let project_ids: Vec<String> = request["projects"]
                .as_array()
                .context("Select at least one project to process")?
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            anyhow::ensure!(
                !project_ids.is_empty(),
                "Select at least one project to process"
            );
            let options: ProcessingOptions = serde_json::from_value(request["options"].clone())?;
            let auto_export = request["auto_export"].as_bool().unwrap_or(false);
            let export_format = request["export_format"]
                .as_str()
                .unwrap_or("srt")
                .to_ascii_lowercase();
            anyhow::ensure!(
                matches!(export_format.as_str(), "srt" | "vtt" | "ass"),
                "Batch export format must be srt, vtt, or ass"
            );
            for pid in &project_ids {
                let report = pipeline::preflight(root, &store.load(pid)?, &options);
                if !report.ready() {
                    return Ok(json!({
                        "preflight": report,
                        "preflight_id": new_id(),
                        "message": "Batch processing has not started. Check the required models and languages."
                    }));
                }
            }
            let mut preferences = options.clone();
            preferences.range = None;
            models::write_json(&root.join("settings.json"), &preferences)?;
            let total = project_ids.len();
            let mut completed = 0usize;
            let mut exported_files = 0usize;
            let active_id = request["active_project"].as_str().unwrap_or("");
            for (idx, pid) in project_ids.iter().enumerate() {
                if cancel.is_cancelled() {
                    break;
                }
                let snap = store.load(pid)?;
                let title = snap.project.title.clone();
                let done = pipeline::process(
                    root,
                    pid,
                    options.clone(),
                    cancel.clone(),
                    &|stage, fraction, msg| {
                        let overall = (idx as f64 + fraction.clamp(0.0, 1.0)) / total as f64;
                        let _ = tx.try_send(json!({
                            "stage": stage,
                            "progress": overall.clamp(0.0, 1.0),
                            "message": format!("[{}/{}] {title} — {msg}", idx + 1, total)
                        }));
                    },
                )
                .await?;
                if auto_export {
                    let export_langs = if done.project.target_languages.is_empty() {
                        vec!["source".to_string()]
                    } else {
                        done.project.target_languages.clone()
                    };
                    for lang_key in export_langs {
                        let effective = if lang_key == "source" {
                            done.project.source_language.as_str()
                        } else {
                            lang_key.as_str()
                        };
                        let style = ExportStyle {
                            rtl_fix: subtitles::is_rtl_language(effective),
                            ..Default::default()
                        };
                        let cues = subtitles::track_subtitles(&done, &lang_key, false)?;
                        let out_path = unique_export_path(
                            &done.project.output_folder,
                            &done.project.title,
                            effective,
                            &export_format,
                        );
                        subtitles::export_verified(&out_path, &cues, &export_format, &style)?;
                        store.record_export(pid, &out_path, &serde_json::to_string(&style)?)?;
                        exported_files += 1;
                    }
                }
                completed += 1;
                if let Ok(history) = history_values(&store, "") {
                    let _ = tx.try_send(json!({"history": history}));
                }
            }
            if !active_id.is_empty() && project_ids.iter().any(|p| p == active_id) {
                if let Ok(snap) = store.load(active_id) {
                    result = snapshot_value(&store, snap);
                }
            }
            result["settings"] = json!(preferences);
            result["message"] = if auto_export {
                json!(format!(
                    "Batch complete: processed {completed}/{total} video(s), exported {exported_files} subtitle file(s)"
                ))
            } else {
                json!(format!(
                    "Batch complete: processed {completed}/{total} video(s)"
                ))
            };
        }
        "relink" => {
            let p = path(&request["path"])?;
            let info = media::probe(&p, cancel).await?;
            let snapshot = store.relink(id, &p, &info)?;
            if let Ok(cache) = store.cache(&snapshot.project.id) {
                let _ =
                    media::poster(&snapshot.project, &cache.join("poster-v2.jpg"), cancel).await;
            }
            result = snapshot_value(&store, snapshot);
        }
        "clear_cache" => {
            store.clear_cache(id)?;
            result["waveform"] = json!([]);
            result["message"] = json!("Generated cache cleared. Project edits retained.");
        }
        "remove" => {
            store.remove(
                id,
                request["cache"].as_bool().unwrap_or(false),
                request["exports"].as_bool().unwrap_or(false),
            )?;
            if request["is_current"].as_bool().unwrap_or(true) {
                result["snapshot"] = Value::Null;
                result["waveform"] = json!([]);
                result["media_url"] = json!("");
            }
            result["message"] =
                json!("Project removed from library. The original video was preserved.");
        }
        "backup" => {
            store.backup(&path(&request["path"])?)?;
            result["message"] = json!("Database backup saved");
        }
        "capabilities" => {
            result["capabilities"] = json!(pipeline::capabilities().await?);
        }
        "model_info" => {
            let preset = request["preset"].as_str().unwrap_or("small");
            result["manifest"] = json!(fetch_preset_manifest(preset).await?);
        }
        "model_manifest" => {
            let manifest: models::ModelDescriptor =
                serde_json::from_slice(&std::fs::read(path(&request["path"])?)?)?;
            manifest.validate()?;
            result["manifest"] = json!(manifest);
        }
        "install_model" => {
            let manifest: models::ModelDescriptor =
                serde_json::from_value(request["manifest"].clone())?;
            models::install(&root.join("models"),&manifest,cancel,|fraction|{let _=tx.try_send(json!({"stage":"download","progress":fraction,"message":format!("Downloading {}",manifest.name)}));}).await?;
            result["manifest"] = Value::Null;
            result["message"] = json!("Model installed; available offline");
        }
        "remove_model" => {
            let model_id = request["model_id"].as_str().context("Missing model_id")?;
            models::remove(&root.join("models"), model_id)?;
            result["message"] = json!(format!("Uninstalled {model_id}"));
        }
        "install_preset_bundle" => {
            let presets: Vec<String> = request["presets"]
                .as_array()
                .context("Missing presets list")?
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            let models_dir = root.join("models");
            let total = presets.len().max(1);
            for (idx, preset) in presets.iter().enumerate() {
                anyhow::ensure!(!cancel.is_cancelled(), "Cancelled");
                let _ = tx.try_send(json!({
                    "stage": "download",
                    "progress": idx as f64 / total as f64,
                    "message": format!("Preparing {preset} ({}/{total})…", idx + 1)
                }));
                let manifest = fetch_preset_manifest(preset).await?;
                if models::resolve(&models_dir, &manifest.id).is_ok() {
                    continue;
                }
                let name = manifest.name.clone();
                models::install(&models_dir, &manifest, cancel, |fraction| {
                    let overall = (idx as f64 + fraction) / total as f64;
                    let _ = tx.try_send(json!({
                        "stage": "download",
                        "progress": overall.clamp(0.0, 1.0),
                        "message": format!("Downloading {name} ({}/{total})", idx + 1)
                    }));
                })
                .await?;
            }
            let default_asr = request["default_asr"].as_str();
            let default_translation = request["default_translation"].as_str();
            if default_asr.is_some() || default_translation.is_some() {
                let mut prefs = std::fs::read(root.join("settings.json"))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<ProcessingOptions>(&b).ok())
                    .unwrap_or_default();
                if let Some(asr) = default_asr {
                    prefs.asr_model = asr.to_string();
                }
                if let Some(tr) = default_translation {
                    prefs.translation_model = tr.to_string();
                }
                models::write_json(&root.join("settings.json"), &prefs)?;
                result["settings"] = json!(prefs);
            }
            let _ = models::write_json(&root.join("onboarding.json"), &true);
            result["onboarding_dismissed"] = json!(true);
            result["message"] = json!("Recommended models installed and ready offline");
        }
        "probe_subtitles" => {
            let snapshot = store.load(id)?;
            let streams = if snapshot.project.media_path.is_file() {
                media::probe(&snapshot.project.media_path, cancel)
                    .await
                    .map(|info| info.subtitle_streams)
                    .unwrap_or_default()
            } else {
                vec![]
            };
            result["subtitle_streams"] = json!(streams);
        }
        "import_subtitles_file" => {
            let p = path(&request["path"])?;
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .map(str::to_ascii_lowercase)
                .context("Select a .srt, .vtt, or .ass subtitle file")?;
            anyhow::ensure!(
                matches!(ext.as_str(), "srt" | "vtt" | "ass"),
                "Only .srt, .vtt, and .ass files are supported"
            );
            let text = std::fs::read_to_string(&p)
                .with_context(|| format!("Cannot read {}", p.display()))?;
            let subs = subtitles::parse(&text, &ext)?;
            let target_lang = request["language"].as_str();
            let (snapshot, count) = store.import_subtitles(id, subs, target_lang)?;
            result = snapshot_value(&store, snapshot);
            result["message"] = json!(format!(
                "Imported {count} subtitles from {}",
                p.file_name().and_then(|n| n.to_str()).unwrap_or("file")
            ));
        }
        "import_subtitles_stream" => {
            let snapshot = store.load(id)?;
            let stream = request["stream"]
                .as_u64()
                .context("Missing subtitle stream index")? as u32;
            let subs =
                media::extract_subtitle_track(&snapshot.project.media_path, stream, cancel).await?;
            let target_lang = request["language"].as_str();
            let (snapshot, count) = store.import_subtitles(id, subs, target_lang)?;
            result = snapshot_value(&store, snapshot);
            result["message"] = json!(format!(
                "Extracted and imported {count} subtitles from video"
            ));
        }
        _ => anyhow::bail!("Unknown action"),
    }
    result["history"] = history_values(&store, request["search"].as_str().unwrap_or(""))?;
    let (models_json, total_bytes) = models_values(root);
    result["models"] = models_json;
    result["models_total_bytes"] = json!(total_bytes);
    Ok(result)
}
