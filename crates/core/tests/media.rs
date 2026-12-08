use subsgen_core::{media, *};
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore = "Requires ffmpeg and ffprobe; run with --ignored"]
async fn import_extract_waveform_and_audio_offset() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("中文 العربية.mkv");
    let output = std::process::Command::new(media::executable("ffmpeg"))
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:s=160x90:d=3",
            "-itsoffset",
            "0.25",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-c:v",
            "ffv1",
            "-c:a",
            "pcm_s16le",
            "-y",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let token = CancellationToken::new();
    let info = media::probe(&path, &token).await.unwrap();
    assert_eq!(info.audio_streams.len(), 1);
    assert_eq!(info.audio_streams[0].start_ms, 250);
    let mut store = Store::open(directory.path().join("data")).unwrap();
    let s = media::import(&mut store, &path, "en", vec![], None, None, &token)
        .await
        .unwrap();
    let wav = directory.path().join("speech.wav");
    media::extract(&s.project, &wav, 2, &token).await.unwrap();
    let peaks = media::waveform(&wav, 2).unwrap();
    assert!(!peaks.is_empty());
    assert!(peaks.iter().all(|p| *p >= 0. && *p <= 1.));
    let slice = directory.path().join("slice.wav");
    media::audio_window(&wav, &slice, 500, 1000).unwrap();
    assert_eq!(hound::WavReader::open(slice).unwrap().duration(), 16000);
    let no_audio = directory.path().join("silent.mp4");
    let status = std::process::Command::new(media::executable("ffmpeg"))
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:s=160x90:d=1",
            "-an",
            "-y",
        ])
        .arg(&no_audio)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(media::probe(&no_audio, &token)
        .await
        .unwrap_err()
        .to_string()
        .contains("no audio"));
}

#[tokio::test]
#[ignore = "Requires ffmpeg and ffprobe; run with --ignored"]
async fn extraction_preserves_internal_timestamp_gaps() {
    let dir = tempfile::tempdir().unwrap();
    let video = dir.path().join("gapped.mkv");
    let status = std::process::Command::new(media::executable("ffmpeg"))
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:s=160x90:d=4",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-af",
            "asetpts=PTS+gte(T\\,1)/TB",
            "-c:v",
            "ffv1",
            "-c:a",
            "pcm_s16le",
            "-y",
        ])
        .arg(&video)
        .status()
        .unwrap();
    assert!(status.success());
    let mut store = Store::open(dir.path().join("data")).unwrap();
    let cancel = CancellationToken::new();
    let s = media::import(&mut store, &video, "en", vec![], None, None, &cancel)
        .await
        .unwrap();
    let wav = dir.path().join("speech.wav");
    media::extract(&s.project, &wav, 2, &cancel).await.unwrap();
    let reader = hound::WavReader::open(&wav).unwrap();
    assert!((reader.duration() as i64 - 48000).abs() < 1000);
    let samples: Vec<i16> = reader.into_samples::<i16>().map(Result::unwrap).collect();
    assert!(
        samples[18000..30000].iter().all(|s| s.abs() < 5),
        "The internal one-second gap must remain silent"
    );
}

#[tokio::test]
#[ignore = "Requires ffmpeg and ffprobe; run with --ignored"]
async fn mux_soft_subtitles_into_mkv_preserves_streams_and_adds_track() {
    let dir = tempfile::tempdir().unwrap();
    let video = dir.path().join("clip.mkv");
    let status = std::process::Command::new(media::executable("ffmpeg"))
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:s=160x90:d=2",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
            "-y",
        ])
        .arg(&video)
        .status()
        .unwrap();
    assert!(status.success());
    let sub_path = dir.path().join("he.ass");
    let cues = vec![subtitles::Subtitle {
        start_ms: 200,
        end_ms: 1800,
        text: "שלום עולם!".into(),
        speaker: Some("Alice".into()),
        color: Some("#FFE066".into()),
    }];
    subtitles::export_verified(
        &sub_path,
        &cues,
        "ass",
        &ExportStyle {
            rtl_fix: true,
            ..ExportStyle::default()
        },
    )
    .unwrap();
    let out_mkv = dir.path().join("clip.subbed.he.mkv");
    let cancel = CancellationToken::new();
    media::mux_subtitles(&video, &sub_path, &out_mkv, "he", "Hebrew", "ass", &cancel)
        .await
        .unwrap();
    let probed = media::probe(&out_mkv, &cancel).await.unwrap();
    assert_eq!(probed.subtitle_streams.len(), 1);
    assert_eq!(probed.subtitle_streams[0].language, "heb");
    assert_eq!(probed.subtitle_streams[0].codec, "ass");
    assert!(probed.subtitle_streams[0].text_based);
    // Non-clobber: muxing again to the same path must fail.
    assert!(
        media::mux_subtitles(&video, &sub_path, &out_mkv, "he", "Hebrew", "ass", &cancel)
            .await
            .is_err()
    );
}
