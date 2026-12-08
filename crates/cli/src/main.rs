use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use subsgen_core::{media, models, pipeline, subtitles, *};
use tokio_util::sync::CancellationToken;

#[derive(Parser)]
#[command(
    name = "subsgen",
    version,
    about = "Local video subtitles — Rust processing and project tools"
)]
struct Args {
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Commands,
}
#[derive(Subcommand)]
enum Commands {
    Doctor,
    Probe {
        video: PathBuf,
    },
    Import {
        video: PathBuf,
        #[arg(long, default_value = "auto")]
        source: String,
        #[arg(long, value_delimiter = ',')]
        targets: Vec<String>,
        #[arg(long)]
        audio_stream: Option<u32>,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    History {
        #[arg(default_value = "")]
        search: String,
    },
    Show {
        project: String,
    },
    Process {
        project: String,
        #[arg(long, default_value = "whisper-small")]
        asr_model: String,
        #[arg(long)]
        diarize: bool,
        #[arg(long, default_value = "m2m100-418m")]
        translation_model: String,
        #[arg(long, default_value = "auto")]
        asr_device: String,
        #[arg(long, default_value = "auto")]
        translation_device: String,
        #[arg(long)]
        threads: Option<usize>,
        #[arg(long, requires = "end_ms")]
        start_ms: Option<i64>,
        #[arg(long, requires = "start_ms")]
        end_ms: Option<i64>,
    },
    Export {
        project: String,
        path: PathBuf,
        #[arg(long, default_value = "source")]
        language: String,
        #[arg(long)]
        bilingual: bool,
        #[arg(long, default_value = "Arial")]
        font: String,
        #[arg(long, default_value_t = 42)]
        font_size: u32,
    },
    Edit {
        project: String,
        cue: String,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        start_ms: Option<i64>,
        #[arg(long)]
        end_ms: Option<i64>,
        #[arg(long)]
        language: Option<String>,
        #[arg(long, requires = "language")]
        translation: Option<String>,
        #[arg(long)]
        source_language: Option<String>,
        #[arg(long)]
        speakers: Option<String>,
    },
    SpeakerName {
        project: String,
        speaker: String,
        label: String,
    },
    Undo {
        project: String,
    },
    Redo {
        project: String,
    },
    Relink {
        project: String,
        video: PathBuf,
    },
    ClearCache {
        project: String,
    },
    Remove {
        project: String,
        #[arg(long)]
        cache: bool,
        #[arg(long)]
        exports: bool,
    },
    Backup {
        path: PathBuf,
    },
    Models {
        #[command(subcommand)]
        command: ModelCommands,
    },
}
#[derive(Subcommand)]
enum ModelCommands {
    List,
    Whisper {
        #[arg(value_parser=["tiny","small","small-q5","small-q8","turbo","turbo-q5","turbo-q8"])]
        preset: String,
    },
    Translation {
        #[arg(value_parser=["m2m100","nllb","madlad"])]
        preset: String,
    },
    Nvidia {
        #[arg(value_parser=["nemotron","parakeet-tdt","parakeet-ctc","diarization"])]
        preset: String,
    },
    Install {
        manifest: PathBuf,
    },
    Register {
        manifest: PathBuf,
        directory: PathBuf,
    },
}
fn device(s: &str) -> Result<Device> {
    Ok(serde_json::from_value(serde_json::Value::String(s.into()))?)
}
fn print(value: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let root = args.data_dir.unwrap_or(Store::default_root()?);
    let mut store = Store::open(&root)?;
    let cancel = CancellationToken::new();
    let signal = cancel.clone();
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        signal.cancel();
    });
    match args.command {
        Commands::Doctor => {
            print(&pipeline::capabilities().await?)?;
            println!("FFmpeg: {}", media::executable("ffmpeg").display());
            println!("Data: {}", root.display());
        }
        Commands::Probe { video } => print(&media::probe(&video, &cancel).await?)?,
        Commands::Import {
            video,
            source,
            targets,
            audio_stream,
            output,
        } => print(
            &media::import(
                &mut store,
                &video,
                &source,
                targets,
                audio_stream,
                output,
                &cancel,
            )
            .await?,
        )?,
        Commands::History { search } => print(&store.list(&search)?)?,
        Commands::Show { project } => print(&store.load(&project)?)?,
        Commands::Process {
            project,
            asr_model,
            diarize,
            translation_model,
            asr_device,
            translation_device,
            threads,
            start_ms,
            end_ms,
        } => {
            let options = ProcessingOptions {
                asr_model,
                diarize,
                translation_model,
                asr_device: device(&asr_device)?,
                translation_device: device(&translation_device)?,
                threads: threads.unwrap_or(cpu_budget()),
                range: start_ms.zip(end_ms),
            };
            print(
                &pipeline::process(
                    &root,
                    &project,
                    options,
                    cancel,
                    &|stage, fraction, message| {
                        eprintln!("{stage}: {:.0}% {message}", fraction * 100.)
                    },
                )
                .await?,
            )?;
        }
        Commands::Export {
            project,
            path,
            language,
            bilingual,
            font,
            font_size,
        } => {
            let snapshot = store.load(&project)?;
            let format = path
                .extension()
                .and_then(|s| s.to_str())
                .context("Use .srt or .ass extension")?;
            let style = ExportStyle {
                font,
                font_size,
                bilingual,
                ..Default::default()
            };
            let cues = subtitles::track_subtitles(&snapshot, &language, bilingual)?;
            subtitles::export_verified(&path, &cues, format, &style)?;
            store.record_export(&project, &path, &serde_json::to_string(&style)?)?;
            println!("Exported and verified {}", path.display());
        }
        Commands::Edit {
            project,
            cue,
            text,
            start_ms,
            end_ms,
            language,
            translation,
            source_language,
            speakers,
        } => {
            let snapshot = store.load(&project)?;
            let mut cue = snapshot
                .cues
                .into_iter()
                .find(|c| c.id == cue)
                .context("Cue not found")?;
            if let Some(speakers) = speakers {
                cue.speaker_ids = speakers
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect();
                cue.speakers_edited = true;
            }
            if let Some(text) = text {
                cue.source_text = text;
            }
            if let Some(start) = start_ms {
                cue.start_ms = start;
            }
            if let Some(end) = end_ms {
                cue.end_ms = end;
            }
            if let Some(language) = source_language {
                validate_language(&language)?;
                cue.source_language = Some(language);
            }
            subtitles::annotate(&mut cue);
            print(&store.edit_cue(&project, cue, language.as_deref(), translation.as_deref())?)?;
        }
        Commands::SpeakerName {
            project,
            speaker,
            label,
        } => print(&store.rename_speaker(&project, &speaker, &label)?)?,
        Commands::Undo { project } => print(&store.undo_redo(&project, false)?)?,
        Commands::Redo { project } => print(&store.undo_redo(&project, true)?)?,
        Commands::Relink { project, video } => {
            let info = media::probe(&video, &cancel).await?;
            print(&store.relink(&project, &video, &info)?)?;
        }
        Commands::ClearCache { project } => store.clear_cache(&project)?,
        Commands::Remove {
            project,
            cache,
            exports,
        } => store.remove(&project, cache, exports)?,
        Commands::Backup { path } => store.backup(&path)?,
        Commands::Models { command } => match command {
            ModelCommands::List => print(&models::installed(&root.join("models"))?)?,
            ModelCommands::Whisper { preset } => {
                let manifest = models::whisper_manifest(&preset).await?;
                eprintln!(
                    "Downloading {} ({:.0} MB, {})",
                    manifest.name,
                    manifest.size() as f64 / 1e6,
                    manifest.license
                );
                models::install(&root.join("models"), &manifest, &cancel, |p| {
                    eprint!("\r{:.0}%", p * 100.)
                })
                .await?;
            }
            ModelCommands::Translation { preset } => {
                let manifest = models::translation_manifest(&preset).await?;
                eprintln!(
                    "Downloading {} ({:.0} MB, {})",
                    manifest.name,
                    manifest.size() as f64 / 1e6,
                    manifest.license
                );
                models::install(&root.join("models"), &manifest, &cancel, |p| {
                    eprint!("\r{:.0}%", p * 100.)
                })
                .await?;
            }
            ModelCommands::Nvidia { preset } => {
                let manifest = models::nemotron_manifest(&preset)?;
                eprintln!(
                    "Downloading {} ({:.0} MB, {})",
                    manifest.name,
                    manifest.size() as f64 / 1e6,
                    manifest.license
                );
                models::install(&root.join("models"), &manifest, &cancel, |p| {
                    eprint!("\r{:.0}%", p * 100.)
                })
                .await?;
            }
            ModelCommands::Install { manifest } => {
                let model: models::ModelDescriptor =
                    serde_json::from_slice(&std::fs::read(manifest)?)?;
                models::install(&root.join("models"), &model, &cancel, |p| {
                    eprint!("\r{:.0}%", p * 100.)
                })
                .await?;
            }
            ModelCommands::Register {
                manifest,
                directory,
            } => print(&models::register_local(
                &root.join("models"),
                &manifest,
                &directory,
            )?)?,
        },
    }
    Ok(())
}
