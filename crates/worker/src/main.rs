use anyhow::{ensure, Context, Result};
use std::{
    io::{BufRead, Read, Write},
    sync::atomic::{AtomicBool, Ordering},
};
use subsgen_core::{domain::*, models, protocol::*};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
    WhisperVadContext, WhisperVadContextParams, WhisperVadParams,
};
static CANCELLED: AtomicBool = AtomicBool::new(false);
unsafe extern "C" fn abort(_: *mut std::ffi::c_void) -> bool {
    CANCELLED.load(Ordering::Relaxed)
}

#[derive(Default)]
struct Engines {
    asr: Option<(std::path::PathBuf, Device, WhisperContext, WhisperState)>,
    vad: Option<(std::path::PathBuf, usize, WhisperVadContext)>,
    #[cfg(feature = "translation")]
    translation: Option<(
        std::path::PathBuf,
        Device,
        usize,
        cxx::UniquePtr<subsgen_translation::ffi::Translator>,
    )>,
}

fn emit(request: &JobRequest, payload: EventPayload) {
    let mut out = std::io::stdout().lock();
    if let Ok(json) = serde_json::to_string(&request.event(payload)) {
        let _ = writeln!(out, "{json}");
        let _ = out.flush();
    }
}
fn capabilities() -> DeviceCapabilities {
    let mut transcription = vec![Device::Cpu];
    if cfg!(all(
        feature = "metal",
        target_os = "macos",
        target_arch = "aarch64"
    )) {
        transcription.push(Device::Metal);
    }
    if cfg!(feature = "cuda") {
        transcription.push(Device::Cuda);
    }
    if cfg!(feature = "vulkan") {
        transcription.push(Device::Vulkan);
    }
    let mut translation = vec![];
    #[cfg(feature = "translation")]
    {
        translation.push(Device::Cpu);
        if subsgen_translation::ffi::cuda_devices() > 0 {
            translation.push(Device::Cuda);
        }
    }
    let mut notes = vec![
        "GPU backends are initialized when a model is loaded; device/driver compatibility is verified then.".into(),
    ];
    if cfg!(all(
        feature = "coreml",
        target_os = "macos",
        target_arch = "aarch64"
    )) {
        notes.push(
            "Apple Neural Engine (CoreML) Whisper encoder support enabled; activates automatically when a matching *-encoder.mlmodelc bundle is installed.".into(),
        );
    }
    DeviceCapabilities {
        transcription,
        translation,
        cpu_threads: cpu_budget(),
        notes,
    }
}
fn run(r: &JobRequest, engines: &mut Engines) -> Result<()> {
    ensure!(r.version == PROTOCOL_VERSION, "Unsupported worker protocol");
    match &r.task {
        WorkerTask::Capabilities => emit(
            r,
            EventPayload::Capabilities {
                capabilities: capabilities(),
            },
        ),
        WorkerTask::Transcribe {
            audio,
            offset_ms,
            duration_ms,
            model,
            vad_model,
            language,
            device,
            threads,
            output,
        } => {
            ensure!(
                capabilities().transcription.contains(device),
                "Transcription backend {device} is not compiled into this worker"
            );
            ensure!((1..=256).contains(threads), "Invalid thread budget");
            let mut reader = hound::WavReader::open(audio)?;
            ensure!(
                reader.spec().channels == 1
                    && reader.spec().sample_rate == 16000
                    && reader.spec().bits_per_sample == 16,
                "Expected 16 kHz mono PCM"
            );
            let total_file_samples = reader.duration() as u64;
            let start_sample = offset_ms
                .map(|ms| (ms.max(0) as u64 * 16).min(total_file_samples))
                .unwrap_or(0);
            let take_samples = duration_ms
                .map(|ms| {
                    (ms.max(0) as u64 * 16).min(total_file_samples.saturating_sub(start_sample))
                })
                .unwrap_or_else(|| total_file_samples.saturating_sub(start_sample));
            ensure!(
                take_samples <= 16000 * 302,
                "Worker audio windows must be at most 302 seconds"
            );
            if start_sample > 0 {
                reader.seek(start_sample as u32)?;
            }
            let samples = reader
                .samples::<i16>()
                .take(take_samples as usize)
                .map(|s| s.map(|s| s as f32 / 32768.))
                .collect::<std::result::Result<Vec<_>, _>>()?;
            // Avoid speech hallucinations for truly silent windows.
            if samples.is_empty()
                || samples.iter().map(|s| s * s).sum::<f32>() / (samples.len() as f32) < 0.0000001
            {
                models::write_json_cache(
                    output,
                    &RawTranscript {
                        language: language.clone(),
                        segments: vec![],
                    },
                )?;
                emit(
                    r,
                    EventPayload::Completed {
                        artifact: output.clone(),
                    },
                );
                return Ok(());
            }
            #[cfg(feature = "translation")]
            {
                engines.translation = None;
            }
            if engines
                .asr
                .as_ref()
                .is_none_or(|(p, d, _, _)| p != model || d != device)
            {
                engines.asr = None;
                let mut context = WhisperContextParameters::default();
                context.use_gpu(*device != Device::Cpu);
                context.flash_attn(match std::env::var("SUBSGEN_FLASH_ATTENTION").as_deref() {
                    Ok("0") => false,
                    Ok("1") => *device != Device::Cpu,
                    _ => *device == Device::Metal,
                });
                let ctx = WhisperContext::new_with_params(
                    model.to_str().context("Model path is not UTF-8")?,
                    context,
                )?;
                let state = ctx.create_state()?;
                engines.asr = Some((model.clone(), device.clone(), ctx, state));
            }
            let (_, _, ctx, state) = engines.asr.as_mut().unwrap();
            let token_eot = ctx.token_eot();
            // Detect speech on the original PCM timeline, then pack speech spans
            // into <= 29.5s Whisper encoder batches separated by short silence so
            // Whisper runs one encoder pass per ~30s of speech instead of once per
            // short utterance, while remapping cues back onto exact speech bounds.
            let speech = {
                if engines
                    .vad
                    .as_ref()
                    .is_none_or(|(path, t, _)| path != vad_model || t != threads)
                {
                    let mut config = WhisperVadContextParams::default();
                    config.set_use_gpu(false);
                    config.set_n_threads((*threads).min(4) as i32);
                    let detector = WhisperVadContext::new(
                        vad_model.to_str().context("Invalid VAD path")?,
                        config,
                    )?;
                    engines.vad = Some((vad_model.clone(), *threads, detector));
                }
                let detector = &mut engines.vad.as_mut().unwrap().2;
                let mut options = WhisperVadParams::default();
                options.set_min_silence_duration(400);
                options.set_min_speech_duration(180);
                options.set_speech_pad(0);
                options.set_samples_overlap(0.);
                detector
                    .segments_from_samples(options, &samples)?
                    .map(|s| ((s.start * 10.).round() as i64, (s.end * 10.).round() as i64))
                    .collect::<Vec<_>>()
            };
            let window_duration_ms = (samples.len() as i64 + 15) / 16;
            let batches = subsgen_core::subtitles::pack_speech_spans(
                &speech,
                window_duration_ms,
                120,
                600,
                29_500,
            );
            let mut segments = Vec::new();
            let mut detected = language.clone();
            let total_batches = batches.len().max(1);
            for (batch_idx, batch) in batches.into_iter().enumerate() {
                ensure!(!CANCELLED.load(Ordering::Relaxed), "Cancelled");
                let total_samples = (batch.last().unwrap().packed_end_ms.max(1000) as usize) * 16;
                let mut packed = vec![0.0f32; total_samples];
                for span in &batch {
                    let src_from = (span.clip_start_ms as usize * 16).min(samples.len());
                    let src_to = (span.clip_end_ms as usize * 16).min(samples.len());
                    let dst_from = (span.packed_start_ms as usize * 16).min(packed.len());
                    let len = src_to
                        .saturating_sub(src_from)
                        .min(packed.len().saturating_sub(dst_from));
                    if len > 0 {
                        packed[dst_from..dst_from + len]
                            .copy_from_slice(&samples[src_from..src_from + len]);
                    }
                }

                let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
                params.set_n_threads(*threads as i32);
                params.set_translate(false);
                params.set_no_context(true);
                params.set_language(if language == "auto" {
                    None
                } else {
                    Some(language)
                });
                params.set_print_special(false);
                params.set_print_progress(false);
                params.set_print_realtime(false);
                params.set_print_timestamps(false);
                params.set_suppress_blank(true);
                params.set_suppress_nst(true);
                params.set_token_timestamps(true);
                params.set_max_len(72);
                params.set_split_on_word(true);
                // Process-wide atomic flag outlives the native callback; no borrowed
                // context or Rust state is accessed by the C callback.
                unsafe {
                    params.set_abort_callback(Some(abort));
                }
                emit(
                    r,
                    EventPayload::Progress {
                        stage: "transcription".into(),
                        fraction: batch_idx as f64 / total_batches as f64,
                        message: format!("Transcribing on {device}"),
                    },
                );
                state.full(params, &packed)?;
                ensure!(!CANCELLED.load(Ordering::Relaxed), "Cancelled");
                detected = whisper_rs::get_lang_str(state.full_lang_id_from_state())
                    .unwrap_or("en")
                    .to_string();
                for s in state.as_iter() {
                    let seg_start = s.start_timestamp() * 10;
                    let seg_end = s.end_timestamp() * 10;
                    let no_speech = s.no_speech_probability();
                    let mut tokens = Vec::with_capacity(s.n_tokens().max(0) as usize);
                    for ti in 0..s.n_tokens() {
                        if let Some(tok) = s.get_token(ti) {
                            let data = tok.token_data();
                            if data.id < token_eot {
                                if let Ok(piece) = tok.to_str_lossy() {
                                    tokens.push(subsgen_core::subtitles::PackedToken {
                                        start_ms: data.t0 * 10,
                                        end_ms: data.t1 * 10,
                                        text: piece.into_owned(),
                                        probability: tok.token_probability(),
                                    });
                                }
                            }
                        }
                    }
                    let text = s.to_string();
                    segments.extend(subsgen_core::subtitles::remap_packed_segment(
                        &batch, seg_start, seg_end, &text, &tokens, no_speech,
                    ));
                }
            }
            models::write_json_cache(
                output,
                &RawTranscript {
                    language: detected,
                    segments,
                },
            )?;
            emit(
                r,
                EventPayload::Completed {
                    artifact: output.clone(),
                },
            );
        }
        WorkerTask::Translate {
            model,
            family,
            source_language,
            target_language,
            texts,
            device,
            threads,
            output,
        } => {
            #[cfg(feature = "translation")]
            {
                ensure!(
                    capabilities().translation.contains(device),
                    "Translation backend {device} is not available"
                );
                validate_language(source_language)?;
                validate_language(target_language)?;
                ensure!(
                    (1..=256).contains(threads) && texts.len() <= 32,
                    "Invalid translation batch or thread budget"
                );
                engines.asr = None;
                if engines
                    .translation
                    .as_ref()
                    .is_none_or(|(p, d, t, _)| p != model || d != device || t != threads)
                {
                    engines.translation = None;
                    let translator = subsgen_translation::ffi::make_translator(
                        model.to_str().context("Invalid model path")?,
                        family,
                        &device.to_string(),
                        *threads,
                    )?;
                    engines.translation =
                        Some((model.clone(), device.clone(), *threads, translator));
                }
                let translator = &mut engines.translation.as_mut().unwrap().3;
                ensure!(!CANCELLED.load(Ordering::Relaxed), "Cancelled");
                let translated = translator.pin_mut().translate_batch(
                    texts,
                    source_language,
                    target_language,
                )?;
                ensure!(!CANCELLED.load(Ordering::Relaxed), "Cancelled");
                models::write_json_cache(output, &translated)?;
                emit(
                    r,
                    EventPayload::Completed {
                        artifact: output.clone(),
                    },
                );
            }
            #[cfg(not(feature = "translation"))]
            {
                let _ = (
                    model,
                    family,
                    source_language,
                    target_language,
                    texts,
                    device,
                    threads,
                    output,
                );
                anyhow::bail!(
                    "This worker has no CTranslate2 runtime; build with --features translation"
                );
            }
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--capabilities") {
        println!("{}", serde_json::to_string(&capabilities())?);
        return Ok(());
    }
    let (tx, rx) = std::sync::mpsc::sync_channel::<JobRequest>(2);
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        let mut active_job = String::new();
        let mut parent_eof = false;
        loop {
            let mut line = String::new();
            match (&mut stdin)
                .take((MAX_MESSAGE_BYTES + 1) as u64)
                .read_line(&mut line)
            {
                Ok(n) if n > 0 && n <= MAX_MESSAGE_BYTES => {}
                _ => {
                    parent_eof = true;
                    break;
                }
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                if v["cancel"] == true && v["job_id"] == active_job {
                    CANCELLED.store(true, Ordering::Relaxed);
                    #[cfg(feature = "translation")]
                    subsgen_translation::ffi::cancel_translation();
                    break;
                }
                if let Ok(request) = serde_json::from_value::<JobRequest>(v) {
                    active_job = request.job_id.clone();
                    if tx.send(request).is_err() {
                        break;
                    }
                }
            }
        }
        drop(tx);
        CANCELLED.store(true, Ordering::Relaxed);
        #[cfg(feature = "translation")]
        subsgen_translation::ffi::cancel_translation();
        if parent_eof {
            // If the parent app died (even via Force Quit / SIGKILL), give native
            // inference a brief window to unwind, then exit so the OS reclaims all
            // loaded model memory (RAM, Metal VRAM, CoreML ANE) immediately.
            std::thread::sleep(std::time::Duration::from_millis(1500));
            std::process::exit(0);
        }
    });
    let mut engines = Engines::default();
    for request in rx {
        if let Err(error) = run(&request, &mut engines) {
            if CANCELLED.load(Ordering::Relaxed) {
                emit(&request, EventPayload::Cancelled);
            } else {
                emit(
                    &request,
                    EventPayload::Failed {
                        code: "inference_failed".into(),
                        message: error.to_string(),
                        retryable: true,
                    },
                );
            }
            std::process::exit(1);
        }
    }
    Ok(())
}
