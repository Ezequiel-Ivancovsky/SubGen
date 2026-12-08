use crate::domain::*;
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

pub fn executable(name: &str) -> PathBuf {
    let env_name = format!("SUBSGEN_{}", name.replace('-', "_").to_uppercase());
    if let Some(path) = std::env::var_os(env_name) {
        return path.into();
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let filename = format!("{name}{}", std::env::consts::EXE_SUFFIX);
            for path in [parent.join(&filename), parent.join("tools").join(&filename)] {
                if path.is_file() {
                    return path;
                }
            }
        }
    }
    name.into()
}

pub async fn checked_output(command: &mut Command, cancel: &CancellationToken) -> Result<Vec<u8>> {
    command
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child=command.spawn().context("Cannot start media tool; install the bundled FFmpeg tools or set SUBSGEN_FFMPEG/SUBSGEN_FFPROBE")?;
    let _pid_guard = crate::ChildPidGuard::register(child.id());
    let result = tokio::select! {
        _=cancel.cancelled()=>anyhow::bail!("Cancelled"),
        output=child.wait_with_output()=>output?,
    };
    ensure!(
        result.status.success(),
        "Media tool failed: {}",
        String::from_utf8_lossy(&result.stderr)
            .chars()
            .take(2000)
            .collect::<String>()
    );
    Ok(result.stdout)
}
fn milliseconds(value: Option<&Value>) -> i64 {
    value
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| v.as_f64())
        })
        .filter(|v| v.is_finite())
        .map(|v| (v * 1000.).round() as i64)
        .unwrap_or(0)
}
pub async fn probe(path: &Path, cancel: &CancellationToken) -> Result<MediaInfo> {
    ensure!(path.is_file(), "Video file is missing");
    let bytes=checked_output(Command::new(executable("ffprobe")).args(["-v","error","-show_entries","format=duration,start_time:stream=index,codec_type,codec_name,channels,start_time:stream_tags=language,title","-of","json"]).arg(path),cancel).await?;
    let v: Value = serde_json::from_slice(&bytes)?;
    let start = milliseconds(v.pointer("/format/start_time"));
    let duration_ms = milliseconds(v.pointer("/format/duration"));
    ensure!(duration_ms > 0, "Video has no usable duration");
    let streams = v["streams"].as_array().context("No media streams found")?;
    ensure!(
        streams.iter().any(|s| s["codec_type"] == "video"),
        "Select a video file"
    );
    let audio_streams = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .map(|s| AudioStream {
            index: s["index"].as_u64().unwrap_or(0) as u32,
            codec: s["codec_name"].as_str().unwrap_or("unknown").into(),
            language: s
                .pointer("/tags/language")
                .and_then(Value::as_str)
                .unwrap_or("und")
                .into(),
            channels: s["channels"].as_u64().unwrap_or(0) as u32,
            start_ms: s
                .get("start_time")
                .map(|v| milliseconds(Some(v)) - start)
                .unwrap_or(0),
        })
        .collect::<Vec<_>>();
    ensure!(!audio_streams.is_empty(), "This video has no audio stream");
    let subtitle_streams = streams
        .iter()
        .filter(|s| s["codec_type"] == "subtitle")
        .map(|s| {
            let codec = s["codec_name"].as_str().unwrap_or("unknown").to_string();
            let text_based = matches!(
                codec.as_str(),
                "subrip" | "srt" | "ass" | "ssa" | "webvtt" | "mov_text" | "text"
            );
            SubtitleStream {
                index: s["index"].as_u64().unwrap_or(0) as u32,
                codec,
                language: s
                    .pointer("/tags/language")
                    .and_then(Value::as_str)
                    .unwrap_or("und")
                    .into(),
                title: s
                    .pointer("/tags/title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .into(),
                text_based,
            }
        })
        .collect::<Vec<_>>();
    Ok(MediaInfo {
        duration_ms,
        audio_streams,
        subtitle_streams,
    })
}

pub async fn extract_subtitle_track(
    media_path: &Path,
    stream_index: u32,
    cancel: &CancellationToken,
) -> Result<Vec<crate::subtitles::Subtitle>> {
    ensure!(media_path.is_file(), "Source video file is missing");
    let bytes = checked_output(
        Command::new(executable("ffmpeg"))
            .args(["-nostdin", "-v", "error", "-i"])
            .arg(media_path)
            .args(["-map", &format!("0:{stream_index}"), "-f", "srt", "-"]),
        cancel,
    )
    .await?;
    let text = String::from_utf8(bytes).context("Extracted subtitle stream is not valid UTF-8")?;
    crate::subtitles::parse(&text, "srt")
}

fn iso2_to_iso3(code: &str) -> &str {
    match code.trim().to_ascii_lowercase().as_str() {
        "en" => "eng",
        "es" => "spa",
        "he" | "iw" => "heb",
        "fr" => "fra",
        "de" => "deu",
        "it" => "ita",
        "pt" => "por",
        "ru" => "rus",
        "zh" => "zho",
        "ja" => "jpn",
        "ko" => "kor",
        "ar" => "ara",
        "hi" => "hin",
        "nl" => "nld",
        "pl" => "pol",
        "tr" => "tur",
        "uk" => "ukr",
        "sv" => "swe",
        "cs" => "ces",
        "da" => "dan",
        "fi" => "fin",
        "el" => "ell",
        "hu" => "hun",
        "no" | "nb" => "nor",
        "ro" => "ron",
        "bg" => "bul",
        "hr" => "hrv",
        "sk" => "slk",
        "sl" => "slv",
        "sr" => "srp",
        "et" => "est",
        "lv" => "lav",
        "lt" => "lit",
        "vi" => "vie",
        "id" => "ind",
        "ms" => "msa",
        "th" => "tha",
        "fa" => "fas",
        "ur" => "urd",
        "bn" => "ben",
        "ta" => "tam",
        "tl" => "tgl",
        "ca" => "cat",
        "gl" => "glg",
        "sw" => "swa",
        "af" => "afr",
        "is" => "isl",
        "sq" => "sqi",
        "ka" => "kat",
        "hy" => "hye",
        "az" => "aze",
        "kk" => "kaz",
        "uz" => "uzb",
        "mk" => "mkd",
        "be" => "bel",
        "cy" => "cym",
        "ga" => "gle",
        _ => "und",
    }
}

/// Losslessly mux a subtitle track into a new MKV or MP4 file without re-encoding
/// video or audio (`-c copy`). Never overwrites an existing destination file.
pub async fn mux_subtitles(
    video_path: &Path,
    subtitle_path: &Path,
    output_path: &Path,
    language: &str,
    title: &str,
    sub_format: &str,
    cancel: &CancellationToken,
) -> Result<()> {
    ensure!(video_path.is_file(), "Source video file is missing");
    ensure!(subtitle_path.is_file(), "Subtitle file is missing");
    ensure!(
        !output_path.exists(),
        "Export destination already exists; choose a new filename"
    );
    let ext = output_path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .context("Output video must end in .mkv or .mp4")?;
    ensure!(
        matches!(ext.as_str(), "mkv" | "mp4" | "mov"),
        "Soft-subtitle muxing supports .mkv, .mp4, or .mov outputs"
    );
    let info = probe(video_path, cancel).await?;
    let new_sub_idx = if ext == "mkv" {
        info.subtitle_streams.len()
    } else {
        0
    };
    let sub_codec = if ext == "mkv" {
        if sub_format == "ass" {
            "ass"
        } else {
            "srt"
        }
    } else {
        "mov_text"
    };
    let iso3 = iso2_to_iso3(language);
    let parent = output_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".{}.partial.{ext}", new_id()));
    let mut cmd = Command::new(executable("ffmpeg"));
    cmd.args(["-nostdin", "-v", "error", "-y", "-i"])
        .arg(video_path)
        .arg("-i")
        .arg(subtitle_path);
    if ext == "mkv" {
        cmd.args([
            "-map",
            "0",
            "-map",
            "1:0",
            "-c",
            "copy",
            &format!("-c:s:{new_sub_idx}"),
            sub_codec,
        ]);
    } else {
        cmd.args([
            "-map", "0:v", "-map", "0:a?", "-map", "1:0", "-c", "copy", "-c:s:0", sub_codec,
        ]);
    }
    cmd.args([
        &format!("-metadata:s:s:{new_sub_idx}"),
        &format!("language={iso3}"),
    ]);
    if !title.trim().is_empty() {
        cmd.args([
            &format!("-metadata:s:s:{new_sub_idx}"),
            &format!("title={}", title.trim()),
        ]);
    }
    cmd.arg(&tmp);
    let run_res = checked_output(&mut cmd, cancel).await;
    if let Err(err) = run_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    let publish = std::fs::hard_link(&tmp, output_path);
    let _ = std::fs::remove_file(&tmp);
    publish?;
    Ok(())
}

pub async fn extract(
    project: &Project,
    output: &Path,
    threads: usize,
    cancel: &CancellationToken,
) -> Result<()> {
    let temporary = output.with_extension("partial.wav");
    let result = checked_output(
        Command::new(executable("ffmpeg"))
            .args(["-nostdin", "-v", "error", "-y", "-threads"])
            .arg(threads.to_string())
            .arg("-i")
            .arg(&project.media_path)
            .args([
                "-map",
                &format!("0:{}", project.audio_stream),
                "-vn",
                "-ac",
                "1",
                "-ar",
                "16000",
                "-af",
                "asetpts=PTS-STARTPTS,aresample=async=1:first_pts=0",
                "-filter_threads",
                &threads.to_string(),
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&temporary),
        cancel,
    )
    .await;
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temporary);
        return Err(e);
    }
    if cfg!(windows) && output.exists() {
        std::fs::remove_file(output)?;
    }
    std::fs::rename(temporary, output)?;
    Ok(())
}
pub async fn poster(project: &Project, output: &Path, cancel: &CancellationToken) -> Result<()> {
    let seek_secs = if project.duration_ms > 3000 {
        (project.duration_ms / 10 / 1000).clamp(1, 60)
    } else {
        0
    };
    let temporary = output.with_extension("partial.jpg");
    let attempt = |seek: i64, filter: &str| {
        let mut cmd = Command::new(executable("ffmpeg"));
        cmd.args(["-nostdin", "-v", "error", "-y"]);
        if seek > 0 {
            cmd.args(["-ss", &seek.to_string()]);
        }
        cmd.arg("-i")
            .arg(&project.media_path)
            .args([
                "-map",
                "0:v:0",
                "-frames:v",
                "1",
                "-vf",
                filter,
                "-q:v",
                "3",
                "-strict",
                "unofficial",
            ])
            .arg(&temporary);
        cmd
    };
    // Pick a representative non-black frame (~10% in, up to 60s) and force even
    // dimensions + full-range 8-bit YUV so 10-bit/HDR/odd-height MKVs encode cleanly.
    let mut primary = attempt(seek_secs, "thumbnail=30,scale=480:-2,format=yuvj420p");
    let ok = checked_output(&mut primary, cancel).await.is_ok()
        && temporary.metadata().is_ok_and(|m| m.len() > 0);
    if !ok {
        let _ = std::fs::remove_file(&temporary);
        let mut fallback = attempt(0, "scale=480:-2,format=yuvj420p");
        checked_output(&mut fallback, cancel).await?;
    }
    ensure!(
        temporary.metadata().is_ok_and(|m| m.len() > 0),
        "Poster frame extraction produced no image"
    );
    if cfg!(windows) && output.exists() {
        std::fs::remove_file(output)?;
    }
    std::fs::rename(&temporary, output)?;
    Ok(())
}

pub fn audio_window(input: &Path, output: &Path, start_ms: i64, length_ms: i64) -> Result<()> {
    let mut reader = hound::WavReader::open(input)?;
    let spec = reader.spec();
    ensure!(
        spec.channels == 1 && spec.sample_rate == 16000 && spec.bits_per_sample == 16,
        "Expected mono 16 kHz PCM audio"
    );
    let start = (start_ms.max(0) as u64 * 16).min(reader.duration() as u64);
    reader.seek(start as u32)?;
    let mut writer = hound::WavWriter::create(output, spec)?;
    for sample in reader
        .samples::<i16>()
        .take((length_ms.max(0) * 16) as usize)
    {
        writer.write_sample(sample?)?;
    }
    writer.finalize()?;
    Ok(())
}
pub fn waveform(input: &Path, _threads: usize) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(input)?;
    let bin = (reader.duration() as usize / 2000).max(1);
    let mut bins = Vec::with_capacity(2001);
    let mut peak = 0i32;
    let mut count = 0;
    for sample in reader.samples::<i16>() {
        peak = peak.max(i32::from(sample?).abs());
        count += 1;
        if count == bin {
            bins.push(peak as f32 / 32768.);
            peak = 0;
            count = 0;
        }
    }
    if count > 0 {
        bins.push(peak as f32 / 32768.);
    }
    Ok(bins)
}

pub async fn import(
    store: &mut crate::Store,
    path: &Path,
    source: &str,
    targets: Vec<String>,
    stream: Option<u32>,
    output_folder: Option<PathBuf>,
    cancel: &CancellationToken,
) -> Result<ProjectSnapshot> {
    validate_language(source)?;
    for t in &targets {
        validate_language(t)?;
    }
    let info = probe(path, cancel).await?;
    let audio = match stream {
        Some(i) => info
            .audio_streams
            .iter()
            .find(|s| s.index == i)
            .context("Selected audio stream does not exist")?,
        None => &info.audio_streams[0],
    };
    let path = path.canonicalize()?;
    let p = Project {
        id: new_id(),
        title: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        media_fingerprint: MediaFingerprint::read(&path)?,
        duration_ms: info.duration_ms,
        audio_stream: audio.index,
        audio_offset_ms: audio.start_ms,
        source_language: source.into(),
        target_languages: targets,
        revision: 0,
        created_at: now(),
        updated_at: now(),
        status: "imported".into(),
        output_folder: output_folder.unwrap_or_else(|| path.parent().unwrap().to_owned()),
        media_path: path,
    };
    let snapshot = ProjectSnapshot {
        speakers: vec![],
        speaker_analysis: None,
        project: p,
        cues: vec![],
        tracks: vec![],
    };
    store.save(&snapshot, None)?;
    let cache = store.cache(&snapshot.project.id)?;
    // Poster failure must not prevent importing otherwise usable media.
    let _ = poster(&snapshot.project, &cache.join("poster-v2.jpg"), cancel).await;
    Ok(snapshot)
}
