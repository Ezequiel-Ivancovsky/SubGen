use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}
pub fn cpu_budget() -> usize {
    std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
        .saturating_sub(2)
        .clamp(1, 8)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaFingerprint {
    pub size: u64,
    pub modified_ms: u128,
}
impl MediaFingerprint {
    pub fn read(path: &Path) -> Result<Self> {
        let m = path.metadata()?;
        Ok(Self {
            size: m.len(),
            modified_ms: m
                .modified()?
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub title: String,
    pub media_path: PathBuf,
    pub media_fingerprint: MediaFingerprint,
    pub duration_ms: i64,
    pub audio_stream: u32,
    pub audio_offset_ms: i64,
    pub source_language: String,
    pub target_languages: Vec<String>,
    pub revision: u64,
    pub created_at: String,
    pub updated_at: String,
    pub status: String,
    pub output_folder: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Cue {
    pub id: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub source_text: String,
    pub source_language: Option<String>,
    pub confidence: Option<f32>,
    #[serde(default)]
    pub low_confidence_words: Vec<String>,
    pub warnings: Vec<String>,
    pub edited: bool,
    #[serde(default)]
    pub speaker_ids: Vec<String>,
    #[serde(default)]
    pub speakers_edited: bool,
}
impl Cue {
    pub fn new(start_ms: i64, end_ms: i64, text: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            start_ms,
            end_ms,
            source_text: text.into(),
            source_language: None,
            confidence: None,
            low_confidence_words: vec![],
            warnings: vec![],
            edited: false,
            speaker_ids: vec![],
            speakers_edited: false,
        }
    }
    pub fn validate(&self, duration_ms: i64) -> Result<()> {
        ensure!(
            self.start_ms >= 0 && self.end_ms > self.start_ms,
            "Cue must have a positive duration and nonnegative start"
        );
        ensure!(self.end_ms <= duration_ms, "Cue extends beyond the video");
        ensure!(!self.source_text.contains('\0'), "Text cannot contain NUL");
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Translation {
    pub cue_id: String,
    pub text: String,
    pub model_id: String,
    pub source_revision: u64,
    pub edited: bool,
    pub stale: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TranslationTrack {
    pub language: String,
    pub cues: Vec<Translation>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub color: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpeakerTurn {
    pub speaker_id: String,
    pub start_ms: i64,
    pub end_ms: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpeakerAnalysis {
    pub model_id: String,
    pub cache_key: String,
    pub turns: Vec<SpeakerTurn>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSnapshot {
    pub project: Project,
    pub cues: Vec<Cue>,
    pub tracks: Vec<TranslationTrack>,
    #[serde(default)]
    pub speakers: Vec<Speaker>,
    #[serde(default)]
    pub speaker_analysis: Option<SpeakerAnalysis>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    #[default]
    Auto,
    Cpu,
    Metal,
    Cuda,
    Vulkan,
}
impl std::fmt::Display for Device {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            serde_json::to_value(self).unwrap().as_str().unwrap()
        )
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub transcription: Vec<Device>,
    pub translation: Vec<Device>,
    pub cpu_threads: usize,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessingOptions {
    pub asr_model: String,
    pub translation_model: String,
    pub asr_device: Device,
    pub translation_device: Device,
    pub threads: usize,
    pub range: Option<(i64, i64)>,
    #[serde(default)]
    pub diarize: bool,
}
impl Default for ProcessingOptions {
    fn default() -> Self {
        Self {
            asr_model: "whisper-small".into(),
            translation_model: "m2m100-418m".into(),
            asr_device: Device::Auto,
            translation_device: Device::Auto,
            threads: cpu_budget(),
            range: None,
            diarize: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioStream {
    pub index: u32,
    pub codec: String,
    pub language: String,
    pub channels: u32,
    pub start_ms: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleStream {
    pub index: u32,
    pub codec: String,
    pub language: String,
    pub title: String,
    pub text_based: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub duration_ms: i64,
    pub audio_streams: Vec<AudioStream>,
    #[serde(default)]
    pub subtitle_streams: Vec<SubtitleStream>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportStyle {
    pub font: String,
    pub font_size: u32,
    pub alignment: u8,
    pub bilingual: bool,
    #[serde(default)]
    pub rtl_fix: bool,
}
impl Default for ExportStyle {
    fn default() -> Self {
        Self {
            font: "Arial".into(),
            font_size: 42,
            alignment: 2,
            bilingual: false,
            rtl_fix: false,
        }
    }
}

pub fn validate_language(language: &str) -> Result<()> {
    ensure!(
        !language.is_empty()
            && language.len() <= 16
            && language
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "Invalid language code"
    );
    Ok(())
}

pub fn normalize_hex_color(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    ensure!(
        trimmed.len() == 7
            && trimmed.starts_with('#')
            && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit()),
        "Speaker color must be a hex color like #FFE066"
    );
    Ok(trimmed.to_ascii_uppercase())
}
