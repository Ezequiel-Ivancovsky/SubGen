use crate::domain::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PROTOCOL_VERSION: u32 = 2;
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobRequest {
    pub version: u32,
    pub job_id: String,
    pub project_id: String,
    pub revision: u64,
    pub task: WorkerTask,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkerTask {
    Capabilities,
    Transcribe {
        audio: PathBuf,
        #[serde(default)]
        offset_ms: Option<i64>,
        #[serde(default)]
        duration_ms: Option<i64>,
        model: PathBuf,
        vad_model: PathBuf,
        language: String,
        device: Device,
        threads: usize,
        output: PathBuf,
    },
    Translate {
        model: PathBuf,
        family: String,
        source_language: String,
        target_language: String,
        texts: Vec<String>,
        device: Device,
        threads: usize,
        output: PathBuf,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobEvent {
    pub version: u32,
    pub job_id: String,
    pub project_id: String,
    pub revision: u64,
    #[serde(flatten)]
    pub payload: EventPayload,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EventPayload {
    Progress {
        stage: String,
        fraction: f64,
        message: String,
    },
    Completed {
        artifact: PathBuf,
    },
    Capabilities {
        capabilities: DeviceCapabilities,
    },
    Failed {
        code: String,
        message: String,
        retryable: bool,
    },
    Cancelled,
}
impl JobRequest {
    pub fn event(&self, payload: EventPayload) -> JobEvent {
        JobEvent {
            version: PROTOCOL_VERSION,
            job_id: self.job_id.clone(),
            project_id: self.project_id.clone(),
            revision: self.revision,
            payload,
        }
    }
    pub fn accepts(&self, event: &JobEvent) -> bool {
        event.version == PROTOCOL_VERSION
            && event.job_id == self.job_id
            && event.project_id == self.project_id
            && event.revision == self.revision
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawTranscript {
    pub language: String,
    pub segments: Vec<Cue>,
}
