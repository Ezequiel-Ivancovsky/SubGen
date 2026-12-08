use crate::domain::*;
use anyhow::{ensure, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::{Component, Path, PathBuf},
};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelFile {
    pub path: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub id: String,
    pub name: String,
    pub family: String,
    pub revision: String,
    pub license: String,
    pub languages: Vec<String>,
    pub files: Vec<ModelFile>,
    pub min_memory_bytes: u64,
}
impl ModelDescriptor {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size_bytes).sum()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_empty()
                && self
                    .id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "Invalid model identifier"
        );
        ensure!(!self.files.is_empty(), "Model manifest contains no files");
        for f in &self.files {
            ensure!(
                Path::new(&f.path)
                    .components()
                    .all(|p| matches!(p, Component::Normal(_))),
                "Unsafe model file path"
            );
            ensure!(
                f.sha256.len() == 64 && f.sha256.chars().all(|c| c.is_ascii_hexdigit()),
                "Missing SHA-256 checksum"
            );
            ensure!(
                f.url.starts_with("https://"),
                "Model downloads must use HTTPS"
            );
        }
        Ok(())
    }
}
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 64];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}
pub fn key(value: &impl Serialize) -> Result<String> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(value)?)))
}
pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    write_json_inner(path, value, true)
}
/// Atomic cache artifact write without per-file fsync; SQLite WAL commits provide durability.
pub fn write_json_cache(path: &Path, value: &impl Serialize) -> Result<()> {
    write_json_inner(path, value, false)
}
fn write_json_inner(path: &Path, value: &impl Serialize, sync: bool) -> Result<()> {
    use std::io::Write;
    let temporary = path.with_extension(format!("{}.partial", new_id()));
    let mut file = std::fs::File::create(&temporary)?;
    file.write_all(&serde_json::to_vec(value)?)?;
    if sync {
        file.sync_all()?;
    }
    drop(file);
    if cfg!(windows) && path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(temporary, path)?;
    Ok(())
}
pub fn installed(root: &Path) -> Result<Vec<ModelDescriptor>> {
    let mut result = Vec::new();
    std::fs::create_dir_all(root)?;
    for entry in std::fs::read_dir(root)? {
        let p = entry?.path().join("manifest.json");
        if p.is_file()
            && !p
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with('.')
        {
            let m: ModelDescriptor = serde_json::from_slice(&std::fs::read(p)?)?;
            m.validate()?;
            result.push(m);
        }
    }
    Ok(result)
}
fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return path.metadata().map(|m| m.len()).unwrap_or(0);
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                total = total.saturating_add(dir_size(&p));
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}
pub fn disk_usage(root: &Path, id: &str) -> u64 {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return 0;
    }
    let folder = root.join(id);
    if folder.is_dir() {
        dir_size(&folder)
    } else {
        0
    }
}
pub fn remove(root: &Path, id: &str) -> Result<()> {
    ensure!(
        !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "Invalid model identifier"
    );
    let folder = root.join(id);
    ensure!(folder.is_dir(), "Model {id} is not installed");
    std::fs::remove_dir_all(&folder)?;
    Ok(())
}
pub fn resolve(root: &Path, id: &str) -> Result<(ModelDescriptor, PathBuf)> {
    if id == "silero-vad" && !root.join(id).join("manifest.json").is_file() {
        let mut candidates = Vec::new();
        if let Some(path) = std::env::var_os("SUBSGEN_BUNDLED_MODELS") {
            candidates.push(PathBuf::from(path));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                candidates.extend([
                    parent.join("../Resources/models"),
                    parent.join("../share/subsgen/models"),
                    parent.join("models"),
                ]);
            }
        }
        for candidate in candidates {
            if candidate != root && candidate.join(id).join("manifest.json").is_file() {
                return resolve(&candidate, id);
            }
        }
    }
    let model = installed(root)?
        .into_iter()
        .find(|m| m.id == id)
        .with_context(|| format!("Model {id} is not installed. Open Models to install it."))?;
    let folder = root.join(&model.id);
    for f in &model.files {
        if let Some(dir_name) = f
            .path
            .strip_suffix(".zip")
            .filter(|p| p.ends_with(".mlmodelc"))
        {
            let extracted = folder.join(dir_name);
            if extracted.is_dir() {
                continue;
            }
            let archive = folder.join(&f.path);
            if archive.metadata().map(|m| m.len()).ok() == Some(f.size_bytes) {
                let _ = extract_coreml_archive(&archive, &folder, dir_name);
                continue;
            }
            anyhow::bail!("CoreML encoder bundle missing or truncated: {}", f.path);
        }
        ensure!(
            folder.join(&f.path).metadata().map(|m| m.len()).ok() == Some(f.size_bytes),
            "Model file missing or truncated: {}",
            f.path
        );
    }
    let path = if matches!(
        model.family.as_str(),
        "whisper" | "vad" | "nemotron" | "diarization"
    ) {
        folder.join(&model.files[0].path)
    } else {
        folder
    };
    Ok((model, path))
}

pub async fn install(
    root: &Path,
    model: &ModelDescriptor,
    cancel: &CancellationToken,
    progress: impl Fn(f64) + Send + Sync,
) -> Result<()> {
    model.validate()?;
    std::fs::create_dir_all(root)?;
    use fs2::FileExt;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(format!(".{}.lock", model.id)))?;
    lock.try_lock_exclusive()
        .context("This model is already being downloaded")?;
    ensure!(
        fs2::available_space(root)? > model.size() + 100_000_000,
        "Insufficient disk space for model download"
    );
    let destination = root.join(&model.id);
    ensure!(
        !destination.join("manifest.json").exists(),
        "Model is already installed"
    );
    let staging = root.join(format!(".{}.download", model.id));
    std::fs::create_dir_all(&staging)?;
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(30))
        .build()?;
    let mut complete = 0u64;
    for file in &model.files {
        if cancel.is_cancelled() {
            anyhow::bail!("Cancelled");
        }
        let target = staging.join(&file.path);
        std::fs::create_dir_all(target.parent().unwrap())?;
        if target.exists()
            && target.metadata()?.len() == file.size_bytes
            && sha256_file(&target)? == file.sha256
        {
            complete += file.size_bytes;
            continue;
        }
        let part = target.with_extension("download-part");
        let mut offset = part.metadata().map(|m| m.len()).unwrap_or(0);
        if offset >= file.size_bytes {
            std::fs::remove_file(&part)?;
            offset = 0;
        }
        let mut request = client.get(&file.url);
        if offset > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let response =
            tokio::select! {_=cancel.cancelled()=>anyhow::bail!("Cancelled"),r=request.send()=>r?}
                .error_for_status()?;
        let append = offset > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        if append {
            let range = response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            ensure!(
                range.starts_with(&format!("bytes {offset}-")),
                "Server returned an invalid resume range"
            );
        } else {
            offset = 0;
        }
        let mut output = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&part)
            .await?;
        let mut stream = response.bytes_stream();
        loop {
            let chunk = tokio::select! {_=cancel.cancelled()=>anyhow::bail!("Cancelled"),next=stream.next()=>next};
            let Some(chunk) = chunk else { break };
            let chunk = chunk?;
            offset += chunk.len() as u64;
            ensure!(
                offset <= file.size_bytes,
                "Model download exceeds expected size"
            );
            output.write_all(&chunk).await?;
            progress((complete + offset) as f64 / model.size().max(1) as f64);
        }
        output.sync_all().await?;
        drop(output);
        ensure!(
            offset == file.size_bytes,
            "Incomplete model download; retry to resume"
        );
        if sha256_file(&part)? != file.sha256 {
            std::fs::remove_file(&part)?;
            anyhow::bail!("Model checksum failed; file removed, retry the download");
        }
        std::fs::rename(part, &target)?;
        if let Some(dir_name) = file
            .path
            .strip_suffix(".zip")
            .filter(|p| p.ends_with(".mlmodelc"))
        {
            extract_coreml_archive(&target, &staging, dir_name)?;
            let _ = std::fs::remove_file(&target);
        }
        complete += file.size_bytes;
    }
    write_json(&staging.join("manifest.json"), model)?;
    std::fs::rename(staging, destination)?;
    progress(1.);
    Ok(())
}

fn extract_coreml_archive(archive: &Path, destination: &Path, expected_dir: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(archive)
        .arg(destination)
        .status()
        .context("Failed to launch ditto to unpack CoreML encoder bundle")?;
    #[cfg(not(target_os = "macos"))]
    let status = std::process::Command::new("unzip")
        .args(["-q", "-o"])
        .arg(archive)
        .arg("-d")
        .arg(destination)
        .status()
        .context("Failed to launch unzip to unpack CoreML encoder bundle")?;
    ensure!(
        status.success(),
        "Failed to unpack CoreML encoder archive {}",
        archive.display()
    );
    ensure!(
        destination.join(expected_dir).is_dir(),
        "CoreML archive did not contain expected bundle {expected_dir}"
    );
    Ok(())
}

/// Resolve Hugging Face LFS objects to an immutable commit and their authoritative
/// SHA-256 metadata before asking the user to download the model.
pub async fn whisper_manifest(quality: &str) -> Result<ModelDescriptor> {
    let (id, name, filename, coreml_zip, memory) = match quality {
        "tiny" => (
            "whisper-tiny",
            "Whisper tiny",
            "ggml-tiny.bin",
            "ggml-tiny-encoder.mlmodelc.zip",
            1_000_000_000,
        ),
        "small" => (
            "whisper-small",
            "Whisper small",
            "ggml-small.bin",
            "ggml-small-encoder.mlmodelc.zip",
            2_000_000_000,
        ),
        "small-q5" => (
            "whisper-small-q5",
            "Whisper small Q5_1",
            "ggml-small-q5_1.bin",
            "ggml-small-encoder.mlmodelc.zip",
            1_500_000_000,
        ),
        "small-q8" => (
            "whisper-small-q8",
            "Whisper small Q8_0",
            "ggml-small-q8_0.bin",
            "ggml-small-encoder.mlmodelc.zip",
            1_750_000_000,
        ),
        "turbo" => (
            "whisper-turbo",
            "Whisper turbo",
            "ggml-large-v3-turbo.bin",
            "ggml-large-v3-turbo-encoder.mlmodelc.zip",
            4_000_000_000,
        ),
        "turbo-q5" => (
            "whisper-turbo-q5",
            "Whisper turbo Q5_0",
            "ggml-large-v3-turbo-q5_0.bin",
            "ggml-large-v3-turbo-encoder.mlmodelc.zip",
            2_500_000_000,
        ),
        "turbo-q8" => (
            "whisper-turbo-q8",
            "Whisper turbo Q8_0",
            "ggml-large-v3-turbo-q8_0.bin",
            "ggml-large-v3-turbo-encoder.mlmodelc.zip",
            3_000_000_000,
        ),
        _ => anyhow::bail!("Unknown Whisper preset"),
    };
    let client = reqwest::Client::new();
    let meta: serde_json::Value = client
        .get("https://huggingface.co/api/models/ggerganov/whisper.cpp?blobs=true")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let revision = meta["sha"].as_str().context("Missing model revision")?;
    let siblings = meta["siblings"].as_array().context("Missing model files")?;
    let entry = siblings
        .iter()
        .find(|f| f["rfilename"] == filename)
        .context("Model artifact not found")?;
    let checksum = entry
        .pointer("/lfs/sha256")
        .and_then(|v| v.as_str())
        .context("Model has no LFS checksum")?;
    let size = entry
        .pointer("/lfs/size")
        .and_then(|v| v.as_u64())
        .context("Model has no size")?;
    let mut files = vec![ModelFile {
        path: filename.into(),
        url: format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/{revision}/{filename}"),
        size_bytes: size,
        sha256: checksum.into(),
    }];
    // On Apple Silicon, bundle the precompiled CoreML encoder so whisper.cpp
    // automatically accelerates the audio encoder on the Apple Neural Engine (NPU).
    if cfg!(all(target_os = "macos", target_arch = "aarch64"))
        && std::env::var("SUBSGEN_DISABLE_COREML_DOWNLOAD").as_deref() != Ok("1")
    {
        if let Some(coreml) = siblings.iter().find(|f| f["rfilename"] == coreml_zip) {
            if let (Some(c_sha), Some(c_size)) = (
                coreml.pointer("/lfs/sha256").and_then(|v| v.as_str()),
                coreml.pointer("/lfs/size").and_then(|v| v.as_u64()),
            ) {
                files.push(ModelFile {
                    path: coreml_zip.into(),
                    url: format!(
                        "https://huggingface.co/ggerganov/whisper.cpp/resolve/{revision}/{coreml_zip}"
                    ),
                    size_bytes: c_size,
                    sha256: c_sha.into(),
                });
            }
        }
    }
    Ok(ModelDescriptor {
        id: id.into(),
        name: name.into(),
        family: "whisper".into(),
        revision: revision.into(),
        license: "MIT".into(),
        languages: vec!["multilingual".into()],
        files,
        min_memory_bytes: memory,
    })
}

pub fn register_local(root: &Path, manifest: &Path, source: &Path) -> Result<ModelDescriptor> {
    let model: ModelDescriptor = serde_json::from_slice(&std::fs::read(manifest)?)?;
    model.validate()?;
    let destination = root.join(&model.id);
    ensure!(!destination.exists(), "Model is already installed");
    for f in &model.files {
        ensure!(
            sha256_file(&source.join(&f.path))? == f.sha256,
            "Checksum mismatch for {}",
            f.path
        );
    }
    let staging = root.join(format!(".{}.{}", model.id, new_id()));
    std::fs::create_dir_all(&staging)?;
    for f in &model.files {
        let p = staging.join(&f.path);
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::copy(source.join(&f.path), p)?;
    }
    write_json(&staging.join("manifest.json"), &model)?;
    std::fs::rename(staging, destination)?;
    Ok(model)
}

pub async fn translation_manifest(preset: &str) -> Result<ModelDescriptor> {
    let (id, name, family, repo, revision, memory) = match preset {
        "m2m100" => (
            "m2m100-418m",
            "M2M100 418M INT8",
            "m2m100",
            "michaelfeil/ct2fast-m2m100_418M",
            "06bd83294674f3737eb929e501aa5beafaa229d8",
            2_000_000_000,
        ),
        "nllb" => (
            "nllb-200-600m",
            "NLLB-200 600M INT8",
            "nllb",
            "JustFrederik/nllb-200-distilled-600M-ct2-int8",
            "main",
            2_500_000_000,
        ),
        "madlad" => (
            "madlad-3b",
            "MADLAD-400 3B INT8",
            "madlad",
            "Heng666/madlad400-3b-mt-ct2-int8",
            "main",
            8_000_000_000,
        ),
        _ => anyhow::bail!("Unknown translation preset"),
    };
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(30))
        .build()?;
    let meta: serde_json::Value = client
        .get(format!(
            "https://huggingface.co/api/models/{repo}/revision/{revision}?blobs=true"
        ))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let revision = meta["sha"].as_str().context("Missing immutable revision")?;
    let mut files = Vec::new();
    for file in meta["siblings"].as_array().context("Missing model files")? {
        let name = file["rfilename"].as_str().context("Invalid file entry")?;
        if !(name == "model.bin"
            || name == "config.json"
            || name.starts_with("shared_vocabulary.")
            || name.starts_with("vocabulary.")
            || name.starts_with("source_vocabulary.")
            || name.starts_with("target_vocabulary.")
            || name == "sentencepiece.bpe.model"
            || name == "spiece.model")
        {
            continue;
        }
        let url = format!("https://huggingface.co/{repo}/resolve/{revision}/{name}");
        let size = file["size"].as_u64().context("Missing model file size")?;
        let checksum = match file.pointer("/lfs/sha256").and_then(|v| v.as_str()) {
            Some(hash) => hash.to_string(),
            None => {
                ensure!(
                    size < 10_000_000,
                    "Missing checksum on large model artifact"
                );
                let bytes = client
                    .get(&url)
                    .send()
                    .await?
                    .error_for_status()?
                    .bytes()
                    .await?;
                ensure!(
                    bytes.len() as u64 == size,
                    "Invalid model metadata response"
                );
                hex::encode(Sha256::digest(&bytes))
            }
        };
        files.push(ModelFile {
            path: name.into(),
            url,
            size_bytes: size,
            sha256: checksum,
        });
    }
    // Some NLLB-200 CT2 repos omit sentencepiece.bpe.model; pull it from Meta's
    // official facebook/nllb-200-distilled-600M repo with verified SHA-256.
    if family == "nllb" && !files.iter().any(|f| f.path == "sentencepiece.bpe.model") {
        let sp_meta: serde_json::Value = client
            .get("https://huggingface.co/api/models/facebook/nllb-200-distilled-600M?blobs=true")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let sp_rev = sp_meta["sha"]
            .as_str()
            .context("Missing NLLB tokenizer revision")?;
        let sp_entry = sp_meta["siblings"]
            .as_array()
            .context("Missing NLLB tokenizer files")?
            .iter()
            .find(|f| f["rfilename"] == "sentencepiece.bpe.model")
            .context("NLLB sentencepiece.bpe.model not found")?;
        let sp_size = sp_entry
            .pointer("/lfs/size")
            .or_else(|| sp_entry.get("size"))
            .and_then(|v| v.as_u64())
            .context("Missing NLLB tokenizer size")?;
        let sp_sha = sp_entry
            .pointer("/lfs/sha256")
            .and_then(|v| v.as_str())
            .context("Missing NLLB tokenizer SHA-256")?;
        files.push(ModelFile {
            path: "sentencepiece.bpe.model".into(),
            url: format!(
                "https://huggingface.co/facebook/nllb-200-distilled-600M/resolve/{sp_rev}/sentencepiece.bpe.model"
            ),
            size_bytes: sp_size,
            sha256: sp_sha.into(),
        });
    }
    ensure!(
        files.iter().any(|f| f.path == "model.bin")
            && files.iter().any(|f| f.path.ends_with(".model")),
        "Converted model lacks weights or tokenizer"
    );
    let languages = if family == "nllb" {
        [
            "en", "es", "he", "fr", "de", "it", "pt", "ru", "zh", "ja", "ko", "ar", "hi", "nl",
            "pl", "tr", "uk", "sv", "cs", "da", "fi", "el", "hu", "no", "nb", "ro", "bg", "hr",
            "sk", "sl", "sr", "et", "lv", "lt", "vi", "id", "ms", "th", "fa", "ur", "bn", "ta",
            "tl", "ca", "gl", "sw", "af", "is", "sq", "ka", "hy", "az", "kk", "uz", "mk", "be",
            "cy", "ga", "mt", "eu", "yi",
        ]
        .into_iter()
        .map(String::from)
        .collect()
    } else {
        meta.pointer("/cardData/language")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str())
                    .filter(|s| *s != "multilingual")
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok(ModelDescriptor {
        id: id.into(),
        name: name.into(),
        family: family.into(),
        revision: revision.into(),
        license: match family {
            "madlad" => "Apache-2.0",
            "nllb" => "CC-BY-NC-4.0",
            _ => "MIT",
        }
        .into(),
        languages,
        files,
        min_memory_bytes: memory,
    })
}

/// NVIDIA artifacts pinned to verified upstream LFS hashes; no floating model aliases.
pub fn nemotron_manifest(preset: &str) -> Result<ModelDescriptor> {
    let json = match preset {
        "nemotron" => include_str!("../../../packaging/catalog/nemotron-3-5.json"),
        "parakeet-tdt" => include_str!("../../../packaging/catalog/parakeet-tdt-0-6b-v3.json"),
        "parakeet-ctc" => include_str!("../../../packaging/catalog/parakeet-ctc-1-1b.json"),
        "diarization" => include_str!("../../../packaging/catalog/nemotron-3-diarization.json"),
        _ => anyhow::bail!("Unknown NVIDIA model"),
    };
    let model: ModelDescriptor = serde_json::from_str(json)?;
    model.validate()?;
    Ok(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_path_traversal() {
        let m = ModelDescriptor {
            id: "test".into(),
            name: "test".into(),
            family: "whisper".into(),
            revision: "abc".into(),
            license: "MIT".into(),
            languages: vec![],
            min_memory_bytes: 0,
            files: vec![ModelFile {
                path: "../escape".into(),
                url: "https://example.com/model".into(),
                size_bytes: 1,
                sha256: "0".repeat(64),
            }],
        };
        assert!(m.validate().is_err());
    }
    #[test]
    fn parakeet_manifests_and_coreml_resolution_work() {
        let tdt = nemotron_manifest("parakeet-tdt").unwrap();
        assert_eq!(tdt.id, "parakeet-tdt-0-6b-v3");
        assert_eq!(tdt.family, "nemotron");
        assert_eq!(tdt.languages.len(), 25);
        assert!(tdt.languages.contains(&"en".into()));
        let ctc = nemotron_manifest("parakeet-ctc").unwrap();
        assert_eq!(ctc.id, "parakeet-ctc-1-1b");
        assert_eq!(ctc.languages, vec!["en"]);

        // Verify models::resolve accepts an extracted .mlmodelc directory without keeping the .zip.
        let dir = tempfile::tempdir().unwrap();
        let model_dir = dir.path().join("whisper-small-q5");
        std::fs::create_dir_all(model_dir.join("ggml-small-encoder.mlmodelc")).unwrap();
        std::fs::write(model_dir.join("ggml-small-q5_1.bin"), b"weights").unwrap();
        let desc = ModelDescriptor {
            id: "whisper-small-q5".into(),
            name: "Whisper small Q5_1".into(),
            family: "whisper".into(),
            revision: "rev".into(),
            license: "MIT".into(),
            languages: vec!["multilingual".into()],
            min_memory_bytes: 1000,
            files: vec![
                ModelFile {
                    path: "ggml-small-q5_1.bin".into(),
                    url: "https://example.com/w.bin".into(),
                    size_bytes: 7,
                    sha256: "0".repeat(64),
                },
                ModelFile {
                    path: "ggml-small-encoder.mlmodelc.zip".into(),
                    url: "https://example.com/c.zip".into(),
                    size_bytes: 999,
                    sha256: "1".repeat(64),
                },
            ],
        };
        write_json(&model_dir.join("manifest.json"), &desc).unwrap();
        let (resolved, weights) = resolve(dir.path(), "whisper-small-q5").unwrap();
        assert_eq!(resolved.id, "whisper-small-q5");
        assert!(weights.ends_with("ggml-small-q5_1.bin"));
    }
}
