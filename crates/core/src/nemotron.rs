//! Isolated, offline native NVIDIA inference. No Python or network access is used.
use crate::{domain::*, media, models, pipeline::Progress, protocol::RawTranscript, subtitles};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio_util::sync::CancellationToken;

pub fn executable() -> PathBuf {
    std::env::var_os("SUBSGEN_NEMO_WORKER")
        .map(PathBuf::from)
        .unwrap_or_else(|| media::executable("nemo-speech"))
}

pub fn locale(language: &str) -> Result<&str> {
    Ok(match language {
        "auto" => "auto", "en" => "en-US", "es" => "es-ES", "fr" => "fr-FR",
        "it" => "it-IT", "pt" => "pt-BR", "nl" => "nl-NL", "de" => "de-DE",
        "tr" => "tr-TR", "ru" => "ru-RU", "ar" => "ar-AR", "hi" => "hi-IN",
        "ja" => "ja-JP", "ko" => "ko-KR", "vi" => "vi-VN", "uk" => "uk-UA",
        "pl" => "pl-PL", "sv" => "sv-SE", "cs" => "cs-CZ", "nb" => "nb-NO",
        "da" => "da-DK", "bg" => "bg-BG", "fi" => "fi-FI", "hr" => "hr-HR",
        "sk" => "sk-SK", "zh" => "zh-CN", "hu" => "hu-HU", "ro" => "ro-RO", "et" => "et-EE",
        _ => anyhow::bail!("Nemotron 3.5 does not support source language '{language}' out of the box. Select Whisper for this language."),
    })
}

pub fn is_nvidia_asr_id(id: &str) -> bool {
    matches!(
        id,
        "nemotron-3-5" | "parakeet-tdt-0-6b-v3" | "parakeet-ctc-1-1b"
    )
}

pub fn supports_prompt_language(model_id: &str) -> bool {
    model_id == "nemotron-3-5"
}

pub struct Request<'a> {
    pub audio: &'a Path,
    pub model: &'a Path,
    pub model_id: &'a str,
    pub output: &'a Path,
    pub language: &'a str,
    pub diarize: bool,
    pub device: &'a Device,
    pub threads: usize,
}
pub struct BatchItem {
    pub audio: PathBuf,
    pub output: PathBuf,
}
pub struct BatchRequest<'a> {
    pub items: &'a [BatchItem],
    pub model: &'a Path,
    pub model_id: &'a str,
    pub language: &'a str,
    pub device: &'a Device,
    pub threads: usize,
    pub stage_dir: &'a Path,
}
fn resolve_device(device: &Device) -> Device {
    if *device == Device::Auto {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Device::Metal
        } else {
            Device::Auto
        }
    } else {
        device.clone()
    }
}
fn batch_concurrency(device: &Device, threads: usize, count: usize) -> usize {
    if let Ok(raw) = std::env::var("SUBSGEN_NEMO_CONCURRENCY") {
        if let Ok(n) = raw.parse::<usize>() {
            return n.clamp(1, 16).min(count.max(1));
        }
    }
    let default = if *device == Device::Cpu {
        (threads / 2).clamp(1, 4)
    } else {
        4
    };
    default.min(count.max(1))
}
/// The child owns its native runtime, so cancellation/crashes cannot take down Qt.
/// Only explicit local model paths are passed, preventing implicit model downloads.
pub async fn run(
    r: &Request<'_>,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<()> {
    ensure!(r.model.is_file(), "NVIDIA model file is missing");
    let selected = resolve_device(r.device);
    let first = attempt(r, &selected, cancel, progress).await;
    if first.is_err()
        && *r.device == Device::Auto
        && selected != Device::Cpu
        && !cancel.is_cancelled()
    {
        progress(
            "fallback",
            0.,
            "NVIDIA acceleration failed; retrying unfinished work on CPU",
        );
        attempt(r, &Device::Cpu, cancel, progress).await
    } else {
        first
    }
}
/// Transcribe multiple audio chunks in one shared `nemo-speech` process with
/// concurrent GPU/CPU batching, avoiding repeated model reloads.
pub async fn run_batch(
    r: &BatchRequest<'_>,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<()> {
    ensure!(r.model.is_file(), "NVIDIA model file is missing");
    if r.items.is_empty() {
        return Ok(());
    }
    if r.items.len() == 1 {
        return run(
            &Request {
                audio: &r.items[0].audio,
                model: r.model,
                model_id: r.model_id,
                output: &r.items[0].output,
                language: r.language,
                diarize: false,
                device: r.device,
                threads: r.threads,
            },
            cancel,
            progress,
        )
        .await;
    }
    let selected = resolve_device(r.device);
    let first = attempt_batch(r, &selected, cancel, progress).await;
    if first.is_err()
        && *r.device == Device::Auto
        && selected != Device::Cpu
        && !cancel.is_cancelled()
    {
        progress(
            "fallback",
            0.,
            "NVIDIA acceleration failed; retrying unfinished work on CPU",
        );
        attempt_batch(r, &Device::Cpu, cancel, progress).await
    } else {
        first
    }
}
async fn attempt_batch(
    r: &BatchRequest<'_>,
    device: &Device,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<()> {
    let run_dir = r.stage_dir.join(format!("nemo-batch-{}", new_id()));
    let in_dir = run_dir.join("in");
    let out_dir = run_dir.join("out");
    std::fs::create_dir_all(&in_dir)?;
    std::fs::create_dir_all(&out_dir)?;
    let cleanup = |dir: &Path| {
        let _ = std::fs::remove_dir_all(dir);
    };
    let result = async {
        for (i, item) in r.items.iter().enumerate() {
            let link = in_dir.join(format!("chunk_{i:04}.wav"));
            if std::fs::hard_link(&item.audio, &link).is_err() {
                std::fs::copy(&item.audio, &link)?;
            }
        }
        let concurrency = batch_concurrency(device, r.threads, r.items.len());
        let mut command = tokio::process::Command::new(executable());
        command
            .arg("transcribe")
            .arg(&in_dir)
            .arg("--model")
            .arg(r.model)
            .arg("--device")
            .arg(device.to_string())
            .args(["--format", "json", "--force", "--no-warmup", "--concurrency"])
            .arg(concurrency.to_string())
            .arg("--output-dir")
            .arg(&out_dir)
            .env("SUBSGEN_CPU_THREADS", r.threads.to_string())
            .env("OMP_NUM_THREADS", r.threads.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if supports_prompt_language(r.model_id) && r.language != "auto" {
            command.args(["--language", locale(r.language)?]);
        }
        let mut child = command.spawn().context(
            "Cannot start NVIDIA runtime. Reinstall SubsGen with the bundled nemo-speech worker.",
        )?;
        let _pid_guard = crate::ChildPidGuard::register(child.id());
        let started = std::time::Instant::now();
        let total = r.items.len();
        let status = loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    anyhow::bail!("Cancelled");
                }
                res = child.wait() => break res?,
                _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {
                    let done = std::fs::read_dir(&out_dir)
                        .map(|d| d.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "json")).count())
                        .unwrap_or(0);
                    progress(
                        "transcription",
                        done as f64 / total.max(1) as f64,
                        &format!("Nemotron recognition · {done}/{total} chunks · {}s elapsed", started.elapsed().as_secs()),
                    );
                }
            }
        };
        ensure!(
            status.success(),
            "NVIDIA transcription worker failed on {device} ({status}). Try CPU or verify the model/runtime installation."
        );
        for (i, item) in r.items.iter().enumerate() {
            let partial = out_dir.join(format!("chunk_{i:04}.json"));
            ensure!(
                partial.is_file(),
                "NVIDIA worker omitted output for chunk {i}"
            );
            ensure!(
                partial.metadata()?.len() <= 64 * 1024 * 1024,
                "NVIDIA output exceeded the supported size"
            );
            let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&partial)?)?;
            let _: Transcript = serde_json::from_value(json.clone())?;
            models::write_json_cache(&item.output, &json)?;
        }
        Ok(())
    }
    .await;
    cleanup(&run_dir);
    result
}
async fn attempt(
    r: &Request<'_>,
    device: &Device,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<()> {
    let partial = r.output.with_extension("native-partial");
    let stage = if r.diarize {
        "diarization"
    } else {
        "transcription"
    };
    let mut command = tokio::process::Command::new(executable());
    command
        .arg(if r.diarize { "diarize" } else { "transcribe" })
        .arg(r.audio)
        .arg("--model")
        .arg(r.model)
        .arg("--device")
        .arg(device.to_string())
        .args(["--format", "json", "--concurrency", "1", "--force"])
        .arg("--output")
        .arg(&partial)
        .env("SUBSGEN_CPU_THREADS", r.threads.to_string())
        .env("OMP_NUM_THREADS", r.threads.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if r.diarize {
        command.args(["--preset", "v3-offline"]);
    } else {
        if supports_prompt_language(r.model_id) && r.language != "auto" {
            command.args(["--language", locale(r.language)?]);
        }
        // Offline full-utterance mode avoids hundreds of tiny streaming graph dispatches.
        command.arg("--no-warmup");
    }
    let mut child = command.spawn().context(
        "Cannot start NVIDIA runtime. Reinstall SubsGen with the bundled nemo-speech worker.",
    )?;
    let _pid_guard = crate::ChildPidGuard::register(child.id());
    let started = std::time::Instant::now();
    let status = loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = child.kill().await; let _ = child.wait().await;
                let _ = std::fs::remove_file(&partial);
                anyhow::bail!("Cancelled");
            }
            result = child.wait() => break result?,
            _ = tokio::time::sleep(std::time::Duration::from_secs(2)) => {
                progress(stage, 0., &format!("Nemotron {} · {}s elapsed", if r.diarize {"speaker detection"} else {"recognition"}, started.elapsed().as_secs()));
            }
        }
    };
    ensure!(status.success(), "NVIDIA {stage} worker failed on {device} ({status}). Try CPU or verify the model/runtime installation.");
    ensure!(
        partial.metadata()?.len() <= 64 * 1024 * 1024,
        "NVIDIA output exceeded the supported size"
    );
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&partial)?)?;
    // Validate the native schema before replacing a previously completed artifact.
    if r.diarize {
        let _: Diarization = serde_json::from_value(json.clone())?;
    } else {
        let _: Transcript = serde_json::from_value(json.clone())?;
    }
    models::write_json_cache(r.output, &json)?;
    std::fs::remove_file(partial)?;
    Ok(())
}
#[derive(Deserialize)]
struct Word {
    word: String,
    start: f64,
    end: f64,
    #[serde(default)]
    confidence: Option<f32>,
}
#[derive(Deserialize)]
struct Transcript {
    text: String,
    languages: Vec<String>,
    words: Vec<Word>,
}
#[derive(Deserialize)]
struct Turn {
    start: f64,
    end: f64,
    speaker: u32,
}
#[derive(Deserialize)]
struct Diarization {
    segments: Vec<Turn>,
}
fn millis(seconds: f64) -> Result<i64> {
    ensure!(
        seconds.is_finite() && (0. ..1e9).contains(&seconds),
        "Invalid native timestamp"
    );
    Ok((seconds * 1000.).round() as i64)
}

pub fn transcript(bytes: &[u8], language: &str, duration: i64) -> Result<RawTranscript> {
    let raw: Transcript = serde_json::from_slice(bytes)?;
    ensure!(
        raw.text.trim().is_empty() || !raw.words.is_empty(),
        "Nemotron returned text without word timestamps; cannot safely create subtitles"
    );
    let detected = if language == "auto" {
        raw.languages
            .first()
            .map(|s| s.split('-').next().unwrap_or("auto"))
            .unwrap_or("auto")
    } else {
        language
    };
    let mut cues: Vec<Cue> = vec![];
    let mut conf_acc: Vec<Vec<(String, f32)>> = vec![];
    let cjk = matches!(detected, "zh" | "ja");
    for word in raw.words {
        let text = word.word.trim();
        if text.is_empty() {
            continue;
        }
        let start = millis(word.start)?.min(duration);
        let end = millis(word.end)?.min(duration);
        ensure!(end >= start, "Invalid native word interval");
        // Zero-duration punctuation attaches to its preceding cue.
        if end == start && cues.is_empty() {
            continue;
        }
        let split = cues.last().is_none_or(|c| {
            start - c.end_ms > 500
                || end - c.start_ms > 6000
                || c.source_text.chars().count() + text.chars().count() > 78
                || c.source_text.ends_with(['.', '?', '!', '。', '！', '？'])
        });
        if split && end > start {
            let mut cue = Cue::new(start, end, text);
            cue.source_language = (detected != "auto").then(|| detected.to_owned());
            cues.push(cue);
            let mut probs = Vec::new();
            if let Some(p) = word.confidence.filter(|p| p.is_finite()) {
                if text.chars().any(char::is_alphanumeric) {
                    probs.push((text.to_string(), p.clamp(0.0, 1.0)));
                }
            }
            conf_acc.push(probs);
        } else if let Some(cue) = cues.last_mut() {
            if !cjk && !text.starts_with([',', '.', '!', '?', ':', ';', '\'', '’']) {
                cue.source_text.push(' ');
            }
            cue.source_text.push_str(text);
            cue.end_ms = cue.end_ms.max(end);
            if let (Some(acc), Some(p)) = (
                conf_acc.last_mut(),
                word.confidence.filter(|p| p.is_finite()),
            ) {
                if text.chars().any(char::is_alphanumeric) {
                    acc.push((text.to_string(), p.clamp(0.0, 1.0)));
                }
            }
        }
    }
    for (cue, probs) in cues.iter_mut().zip(conf_acc) {
        if !probs.is_empty() {
            let mean = probs.iter().map(|(_, p)| *p).sum::<f32>() / probs.len() as f32;
            let min_word = probs.iter().map(|(_, p)| *p).fold(1.0_f32, f32::min);
            cue.confidence = Some((0.35 * mean + 0.65 * min_word).clamp(0.0, 1.0));
            for (w, p) in probs {
                if p < subtitles::LOW_CONFIDENCE_THRESHOLD {
                    let clean = w
                        .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
                        .to_string();
                    if !clean.is_empty() && !cue.low_confidence_words.contains(&clean) {
                        cue.low_confidence_words.push(clean);
                    }
                }
            }
        }
        cue.source_text = subtitles::wrap_text(&cue.source_text, 42);
        subtitles::annotate(cue);
        cue.validate(duration)?;
    }
    Ok(RawTranscript {
        language: detected.to_owned(),
        segments: cues,
    })
}

pub fn analysis(
    bytes: &[u8],
    offset: i64,
    duration: i64,
    cache_key: String,
) -> Result<SpeakerAnalysis> {
    let raw: Diarization = serde_json::from_slice(bytes)?;
    let mut turns = vec![];
    for turn in raw.segments {
        ensure!(
            (1..=8).contains(&turn.speaker),
            "Invalid Nemotron speaker index"
        );
        let start = (millis(turn.start)? + offset).clamp(0, duration);
        let end = (millis(turn.end)? + offset).clamp(0, duration);
        if end > start {
            turns.push(SpeakerTurn {
                speaker_id: format!("speaker-{}", turn.speaker),
                start_ms: start,
                end_ms: end,
            });
        }
    }
    turns.sort_by_key(|t| t.start_ms);
    Ok(SpeakerAnalysis {
        model_id: "nemotron-3-diarization".into(),
        cache_key,
        turns,
    })
}
/// Multiple overlapping speakers are retained. Explicit user assignments always win.
pub fn assign_speakers(snapshot: &mut ProjectSnapshot) {
    let Some(analysis) = &snapshot.speaker_analysis else {
        return;
    };
    for turn in &analysis.turns {
        if !snapshot.speakers.iter().any(|s| s.id == turn.speaker_id) {
            snapshot.speakers.push(Speaker {
                id: turn.speaker_id.clone(),
                label: turn.speaker_id.replace("speaker-", "Speaker "),
                color: None,
            });
        }
    }
    for cue in &mut snapshot.cues {
        if cue.speakers_edited {
            continue;
        }
        cue.speaker_ids.clear();
        for turn in &analysis.turns {
            if turn.start_ms >= cue.end_ms {
                break;
            }
            if turn.end_ms > cue.start_ms && !cue.speaker_ids.contains(&turn.speaker_id) {
                cue.speaker_ids.push(turn.speaker_id.clone());
            }
        }
    }
}

/// Returns audio-relative ranges without losing per-cue language overrides.
pub fn language_ranges(
    snapshot: &ProjectSnapshot,
    start: i64,
    end: i64,
) -> Vec<(i64, i64, String)> {
    let offset = snapshot.project.audio_offset_ms;
    let mut boundaries = vec![start, end];
    for cue in snapshot.cues.iter().filter(|c| c.source_language.is_some()) {
        for boundary in [cue.start_ms - offset, cue.end_ms - offset] {
            if boundary > start && boundary < end {
                boundaries.push(boundary);
            }
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    let mut ranges: Vec<(i64, i64, String)> = vec![];
    for pair in boundaries.windows(2) {
        let language = snapshot
            .cues
            .iter()
            .find(|c| c.start_ms <= pair[0] + offset && c.end_ms > pair[0] + offset)
            .and_then(|c| c.source_language.as_ref())
            .unwrap_or(&snapshot.project.source_language)
            .clone();
        if let Some(previous) = ranges.last_mut().filter(|r| r.2 == language) {
            previous.1 = pair[1];
        } else {
            ranges.push((pair[0], pair[1], language));
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_words_keep_silence_and_detected_language() {
        let raw=br#"{"text":"Hello world. Again!","languages":["en-US"],"words":[{"word":"Hello","start":3.0,"end":3.3},{"word":"world.","start":3.35,"end":4.0},{"word":"Again!","start":8.0,"end":9.0}]}"#;
        let t = transcript(raw, "auto", 10000).unwrap();
        assert_eq!(t.language, "en");
        assert_eq!(t.segments.len(), 2);
        assert_eq!((t.segments[0].start_ms, t.segments[0].end_ms), (3000, 4000));
        assert_eq!(t.segments[1].start_ms, 8000);
        assert!(transcript(
            br#"{"text":"words","languages":[],"words":[]}"#,
            "en",
            10000
        )
        .is_err());
        assert!(locale("he").is_err());
        assert_eq!(locale("zh").unwrap(), "zh-CN");
    }
    #[test]
    fn diarization_validates_indices_and_preserves_offset_and_overlap() {
        let a=analysis(br#"{"segments":[{"start":0.2,"end":1.2,"speaker":1},{"start":0.5,"end":2.0,"speaker":2}]}"#,500,3000,"key".into()).unwrap();
        assert_eq!(a.turns[0].start_ms, 700);
        assert_eq!(a.turns[1].end_ms, 2500);
        assert!(analysis(
            br#"{"segments":[{"start":0,"end":1,"speaker":9}]}"#,
            0,
            3000,
            "key".into()
        )
        .is_err());
    }
}
