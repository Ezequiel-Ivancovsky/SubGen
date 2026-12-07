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
    view: Value,
}
impl Default for BackendRust {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel(64);
        let root = Store::default_root().unwrap_or_else(|_| PathBuf::from(".subsgen"));
        let view = json!({"history":[],"snapshot":null,"models":[],"busy":false,"progress":0,"stage":"","message":"Ready","error":"","waveform":[],"probe":null,"manifest":null,"capabilities":null});
        let mut result = Self {
            state: QString::from(view.to_string()),
            root,
            tx,
            rx,
            cancel: CancellationToken::new(),
            busy: false,
            view,
        };
        let settings = std::fs::read(result.root.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<ProcessingOptions>(&b).ok())
            .unwrap_or_default();
        result.view["settings"] = json!(settings);
        match Store::open(&result.root) {
            Ok(store) => {
                let _ = store.recover_jobs();
                let projects = store.list("").unwrap_or_default();
                result.view["history"] = history_values(&store, "").unwrap_or(json!([]));
                result.view["models"] =
                    json!(models::installed(&result.root.join("models")).unwrap_or_default());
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
        // Fast local cue edits run silently without toggling `busy`, so typing
        // in the subtitle editor never locks controls, steals focus, or flashes progress.
        if request["action"] == "edit" {
            let root = self.rust().root.clone();
            let outcome: anyhow::Result<Value> = (|| {
                let mut store = Store::open(&root)?;
                let id = request["project"].as_str().unwrap_or("");
                let mut cue: Cue = serde_json::from_value(request["cue"].clone())?;
                subtitles::annotate(&mut cue);
                let language = request["language"].as_str().filter(|s| *s != "source");
                let snapshot =
                    store.edit_cue(id, cue, language, request["translation"].as_str())?;
                let mut result = json!({
                    "snapshot": snapshot,
                    "error": "",
                    "message": "Saved",
                });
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
                    self.as_mut().rust_mut().view["message"] = json!("Could not save edit");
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
        std::thread::spawn(move || {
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
                .context("Use a .srt or .ass filename")?;
            let cues = subtitles::track_subtitles(
                &snapshot,
                request["language"].as_str().unwrap_or("source"),
                style.bilingual,
            )?;
            subtitles::export_verified(&output, &cues, format, &style)?;
            store.record_export(id, &output, &serde_json::to_string(&style)?)?;
            result["message"] = json!(format!("Exported and verified {}", output.display()));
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
            result["snapshot"] = Value::Null;
            result["waveform"] = json!([]);
            result["media_url"] = json!("");
            result["message"] = json!("Project deleted. The original video was preserved.");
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
            result["manifest"] = json!(if preset == "m2m100" || preset == "madlad" {
                models::translation_manifest(preset).await?
            } else if matches!(
                preset,
                "nemotron" | "parakeet-tdt" | "parakeet-ctc" | "diarization"
            ) {
                models::nemotron_manifest(preset)?
            } else {
                models::whisper_manifest(preset).await?
            });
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
        _ => anyhow::bail!("Unknown action"),
    }
    result["history"] = history_values(&store, request["search"].as_str().unwrap_or(""))?;
    result["models"] = json!(models::installed(&root.join("models"))?);
    Ok(result)
}
