# SubsGen

A local video subtitle editor written in Rust with a Qt Quick interface. Import a video, recognize speech with Whisper or Nemotron 3.5, identify and name speakers with Nemotron 3 Diarization, translate with M2M100 or MADLAD, edit alongside playback, and export verified SRT or ASS files. Media and transcripts stay on your computer. Installed models work offline.

## Build and run

Requires Rust stable, a C++17 toolchain, CMake, Qt 6.8+ with Quick/Quick Controls/Multimedia, and FFmpeg/ffprobe. The desktop application does **not** require Python. The optional native dependency build script uses Python on the developer machine only.

On macOS, install development dependencies:

```sh
brew install rust cmake qtbase qtdeclarative qtmultimedia ffmpeg
python3 scripts/build_native.py
python3 scripts/build_nemo.py
cargo build --release -p subsgen-desktop -p subsgen-cli -p subsgen-worker \
  --features subsgen-worker/metal,subsgen-worker/translation
target/release/subsgen-desktop
```

The build script installs CTranslate2 and SentencePiece under `.tools/native`. If using externally installed libraries, set `SUBSGEN_NATIVE_PREFIX` and `SENTENCEPIECE_PREFIX` to their installation prefixes. Set `QMAKE` if the desired Qt installation is not first on PATH.

On Windows, use the MSVC Rust target, Visual Studio 2022 C++ tools, CMake, Qt MSVC binaries, and FFmpeg. Run the native build script from a Visual Studio developer shell, then build with `--features subsgen-worker/translation`. Keep native DLLs beside the worker or on PATH while developing. On Linux, use a C++ compiler, CMake, libclang, OpenMP, Qt development packages and FFmpeg, then use the same CPU build command. Native code is compiled on each target OS.

The default Cargo workspace builds the headless core, CLI, and CPU transcription worker without Qt or CTranslate2:

```sh
cargo build
cargo run -p subsgen-cli -- --help
```

That default worker reports translation as unavailable. Build the `translation` feature before translating; the UI never substitutes fake translation results.

## First use

1. Open **Models**, choose Whisper small and M2M100 418M, inspect the displayed size/license/revision, and download them. Whisper turbo and MADLAD are optional larger downloads.
2. Open or drop a video, select its audio stream, spoken language (`auto`, `en`, `es`, `zh`, `ar`, etc.), target languages, quality and output folder.
3. Check **Settings** for model/device choices and the CPU thread limit, then click **Process**. Cancel retains completed transcription windows and translated groups; click Process again to retry unfinished work.
4. Select a cue to seek. Edit text, millisecond timing, line breaks or a segment’s language. Changes autosave; Undo/Redo survives reopening. **Reprocess range** uses the selected cue’s time interval and language override.
5. Select a source/translated track, review warnings, and export. Changed source text marks translations stale. Review and confirm manual translations before exporting. SRT stores text/timing; ASS adds font, placement and bilingual output. Existing files are not overwritten.

Language coverage comes from the selected model, not a promise of equal translation quality. Sentence-group translation is redistributed over the original cue intervals; inspect splits and reading speed, especially for distant language pairs. The overlay previews the supported style subset, not arbitrary third-party ASS effects.

## Acceleration

| Hardware | Recognition build feature | Translation |
| --- | --- | --- |
| Apple Silicon | `metal` | CPU with Accelerate/Ruy or OpenMP |
| Intel Mac | CPU | CPU |
| NVIDIA Windows/Linux | `cuda` | CUDA-enabled CTranslate2 |
| AMD/Intel Windows/Linux | `vulkan` | CPU |
| No compatible GPU | CPU | CPU |

Build CUDA CTranslate2 with `python scripts/build_native.py --cuda` and the CUDA toolkit installed. Vulkan Whisper requires Vulkan headers/tools. Keep a CPU worker named `subsgen-worker` and ship accelerator builds alongside it as `subsgen-worker-cuda` or `subsgen-worker-vulkan` (plus `.exe` on Windows). Native CUDA dependencies stay outside the GUI executable. Never replace the CPU worker with a CUDA-only dependency chain.

**Auto** tries the applicable backend and falls back to CPU after initialization/inference failure, retaining finished artifacts. Explicit device selections fail with an explanation rather than silently changing devices. Compiled backend availability is not proof that a particular driver/device has passed validation.

Apple Metal recognition and CPU CTranslate2 have been exercised locally. Windows/Linux CUDA and Vulkan require the hardware test matrix before being advertised as validated release targets. Minimum OS targets are macOS 13+, Windows 10 22H2/11 x64, and Ubuntu 22.04/24.04 x64; these need packaged-build testing on those actual versions.

## Command line

```sh
subsgen doctor
subsgen models whisper small
subsgen models translation m2m100
subsgen import video.mp4 --source auto --targets es,zh,ar
subsgen history
subsgen process PROJECT_ID --asr-device auto --translation-device cpu --threads 4
subsgen export PROJECT_ID subtitles.srt --language es
subsgen export PROJECT_ID bilingual.ass --language es --bilingual
subsgen show PROJECT_ID
subsgen backup backup.sqlite3
```

Use `--data-dir DIR` for a separate library, or set `SUBSGEN_DATA_DIR`. `models install manifest.json` installs a verified downloadable model package. `models register manifest.json DIRECTORY` verifies and copies a prepared offline package. Manifests record ID, model family, immutable revision, license, language codes, minimum free memory and each file’s HTTPS URL, byte size and SHA-256 hash.

Executables resolve from the app bundle first, then PATH. Overrides are `SUBSGEN_FFMPEG`, `SUBSGEN_FFPROBE`, `SUBSGEN_SUBSGEN_WORKER`, and `SUBSGEN_WORKER_CPU/METAL/CUDA/VULKAN`. Prefer the device-specific worker overrides for testing.

## Data and recovery

The per-user application data directory holds `projects.sqlite3`, `models/`, `cache/`, and `settings.json`. Original media stays in place. SQLite uses WAL and transactions; source revisions protect edits from stale worker results. Model downloads resume from verified byte ranges and publish only after checksum validation. Model files and PCM audio are kept outside SQLite.

Local `diagnostics.jsonl` logs job identifiers, stages and outcomes without media paths, transcripts or native error text. It rotates after 2 MB and retains one previous file. Nothing is uploaded automatically.

A global processing lock enforces one active pipeline across app instances. Each inference worker retains one model between requests and releases it at the stage boundary. Audio windows are bounded to 30 seconds with two seconds of overlap. Extraction preserves gaps in the source audio timeline as well as the initial stream offset.

Changing or losing a source file requires **Relink video**. Clearing cache preserves cue edits and installed models. Removing a project offers separate cache/export choices and preserves the original video. Before range reprocessing, the prior snapshot is also retained in the cache; successful processing can be undone. Manual translations mapped to replacement cues remain marked for review.

## Verification

```sh
cargo test -p subsgen-core -p subsgen-cli --locked
cargo test -p subsgen-core --test media -- --ignored
cargo clippy -p subsgen-core -p subsgen-cli -- -D warnings
cargo fmt --all -- --check
```

The ignored media test needs FFmpeg and verifies actual extraction, stream offsets, Unicode paths, waveform generation and missing-audio errors. The other tests cover subtitle serialization, Unicode wrapping, timestamp validation, edit transactions, translation freshness, undo/redo, cache deletion, WAL backups and worker identity checks. CI definitions build the core and Qt desktop on macOS, Windows and Ubuntu.

Local inference checks use a public speech sample, multilingual Whisper tiny, and the real M2M100 weights. They exercise Metal ASR, Spanish/Chinese/Arabic translation, and multiple windows on a longer recording. Tiny is an engineering smoke-test model; the product default is Whisper small. See `docs/validation.md` for measured verification and remaining release gates.

## Packaging

### Processing performance

Translation uses bounded batches of eight groups, sorted by source language and input length. Same-language tracks copy the source exactly; source-only copying needs no translation model. Completed groups retain individual resumable checkpoints and update only their translation rows in SQLite. Manual translations remain protected. Whisper reuses inference state with text context disabled between spans, and reuses its CPU speech detector. Metal defaults to Flash Attention; CPU/CUDA/Vulkan keep their previous attention defaults. Auto still falls back to CPU on accelerated inference failure.

Developer tuning: `SUBSGEN_TRANSLATION_BATCH=1..32` controls batch size; `SUBSGEN_TRANSLATION_REPLICAS=1..4` splits the selected CPU thread budget across replicas (default one). `SUBSGEN_FLASH_ATTENTION=0` disables Flash Attention, and `=1` opts in on GPU backends. Additional replicas were slower for the default small-batch test, so they are not enabled automatically. Each job writes transcript-free `performance-latest.json` in its project cache with elapsed time and stage durations. The measured stage wall times include checkpoint/database work; they are not kernel profiling.

Reproduce native translation comparisons with `scripts/benchmark_workers.py`; use `scripts/test_speech_gaps.py --device metal` for speech timing/reused-state checks. These require existing model files and do not download anything. Transcription and translation remain sequential to preserve the default one-model memory limit; Core ML/ANE and simultaneous CPU/GPU stages are not enabled by this update.

```sh
python3 scripts/fetch_bundled_models.py
python3 scripts/package.py
```

Speech detection is bundled (Silero VAD 6.2, 885 KB); it needs no user download. For development, set `SUBSGEN_BUNDLED_MODELS="$PWD/.tools/bundled-models"`. Whisper transcribes detected speech spans independently and maps each result back to the original timeline, leaving silent gaps. Recognition timing remains approximate. Existing projects retain their cues until **Re-transcribe…** is selected; this replaces source cues and resets undo history, with previous edits archived in project cache.

Playback offers volume, mute, audio-track and output-device controls. **Delete…** in the project toolbar opens a confirmation with separate cache/export deletion options; original media is preserved. Processing checks all required models and supported target languages before extraction, then opens an actionable dialog if setup is incomplete.

**Preview subtitles** above the player selects the original or a generated translation for the overlay and cue editor. **Show** hides the overlay; **Include original** enables bilingual preview. **Export… → Export language** selects the output track independently of the preview. Choose a destination to save SRT or ASS; bilingual export uses ASS. Incomplete or stale translations must be processed or reviewed before export. To add a language, choose **Translation languages…**, set the target language codes, then **Process**; existing transcription is reused.

This packages release binaries plus FFmpeg/ffprobe. macOS uses `macdeployqt` and produces an app/DMG; Windows uses `windeployqt` and Inno Setup; Linux uses `linuxdeploy`, its Qt plugin, and AppImage support. Qt’s multimedia backend must ship with the matching FFmpeg libraries, independently of the command-line helper versions.

**The Qt FFmpeg multimedia plugin is mandatory.** FFmpeg command-line binaries do not provide Qt playback support. Some Homebrew Qt builds include only the native macOS backend, which does not open MKV. For the pinned Homebrew Qt 6.11.2 development setup:

```sh
python3 scripts/build_qt_media.py
python3 scripts/package.py --qt-media-plugin \
  .tools/qt-multimedia-build/share/qt/plugins/multimedia/libffmpegmediaplugin.dylib
```

The build recipe pins matching Qt source and compile-time Vulkan headers; it does not install a Python runtime in the application. The packager rejects bundles missing the playback plugin and removes development-machine library search paths. A real Qt video-decode/seek regression harness is in `tests/playback`; run it against both MP4 and HEVC/AAC MKV before publishing packages.

macOS signing uses `SUBSGEN_SIGN_IDENTITY`; notarization uses a preconfigured `SUBSGEN_NOTARY_PROFILE`. Windows signing uses `SUBSGEN_WINDOWS_CERT_THUMBPRINT`. Without publisher credentials, macOS packages are ad-hoc signed for local testing and Windows installers remain unsigned. The packager audits bundled native dependencies and sets the actual minimum macOS version from their deployment targets. **The local Homebrew-based package requires macOS 26**, although the product's intended minimum remains 13 with compatible dependency builds. Use `--app-only` to skip DMG creation. Read `THIRD_PARTY.md` before redistributing dependency binaries. Windows/Linux package generation and hardware certification must run on their respective systems.

## Nemotron and speaker labels

In **Models**, install **Nemotron 3.5 ASR** (742 MB) and, optionally, **Nemotron 3 speakers** (107 MB). Select Nemotron in **Processing settings** or the import screen, and choose an explicit spoken language at import. Whisper remains the option for automatic language detection. Enable **Identify speakers** to run Nemotron 3 Diarization with either recognition engine. For an existing transcript, Process adds speaker detection; use Retranscribe to replace recognition with the newly selected model.

Select a cue and use **Assign…** to correct its speakers, or **Names…** to rename a speaker throughout the project. Multiple speakers can be assigned to overlapping speech. Assignments and names autosave, support undo/redo, and survive reopening. The preview's **Speaker names** toggle controls name display; SRT/ASS exports retain their existing text format. Automatic labels are anonymous, not real-world identity recognition; the model supports up to eight speakers.

The isolated native NVIDIA runtime requires no Python and passes only installed local model paths. CPU execution uses the configured thread budget. Apple Silicon Metal has been exercised locally; CUDA/Vulkan builds are configurable via `scripts/build_nemo.py --backend`, but require target hardware validation. Whisper remains available for languages outside Nemotron's 28 base languages. Five-minute recognition windows checkpoint finished work; diarization processes the full recording in one native streaming pass to keep speaker identities consistent and saves completed turns. An interrupted diarization pass restarts from its beginning. Manual speaker assignments are preserved on reprocessing.

For development, set `SUBSGEN_NEMO_WORKER` to the built `nemo-speech` executable; packaged apps find it beside the other workers. Runtime source is pinned in `scripts/build_nemo.py`, including the bundled thread-budget patch. Run real-model acceptance with `scripts/acceptance_nemotron.py --runtime PATH --models MODEL_DIR --output NEW_TEST_DIR --device cpu` (or metal). These tests use isolated projects and public speech.
