# SubsGen

A local-first video subtitle generator and editor written in Rust with a Qt Quick 6 interface. Import MP4, MOV, or MKV videos (single or batch), recognize speech with hardware-accelerated Whisper (CoreML NPU + Metal GPU) or NVIDIA Parakeet / Nemotron models, identify and color-code speakers with Nemotron 3 Diarization, translate offline with NLLB-200, M2M100, or MADLAD, edit alongside live video playback and interactive waveform scrubbing, and export verified SRT, WebVTT (`.vtt`), styled ASS, or losslessly soft-muxed MKV/MP4 videos.

Media, transcripts, and edits stay on your computer. Once models are downloaded, everything runs 100% offline.

## Key Features

- **Fast local speech recognition**
  - **Whisper** (`small`, `small-q5`, `small-q8`, `turbo`, `turbo-q5`, `turbo-q8`) covering 99 languages, with bundled Silero VAD span packing (`<= 29.5s` packed encoder batches), Metal Flash Attention, and automatic **CoreML Apple Neural Engine (ANE)** encoder acceleration on Apple Silicon.
  - **NVIDIA Parakeet TDT 0.6B v3** (25 European languages), **Parakeet CTC 1.1B** (English), and **Nemotron 3.5 ASR** via the isolated native `nemo-speech` runtime in offline batched mode with shared-model concurrency.
- **Offline multilingual translation**
  - **NLLB-200 600M INT8** (recommended — strong Hebrew, Arabic, and European quality), **M2M100 418M INT8** (fast), and **MADLAD-400 3B INT8** (large) via native CTranslate2 + SentencePiece.
  - Batched multi-replica CPU decoding with beam search (`beam_size=2`), repetition penalty (`1.15`), 3-gram repeat blocking, and input-scaled decoding length limits to prevent hallucination loops.
  - **Concurrent pipelining**: on multi-window videos with GPU/ANE recognition, translation begins on CPU as soon as the first ASR windows finish.
- **Modern Studio UI**
  - Dedicated **Video Library** page (thumbnails, search, status filters, trash removal with confirmation, and **Batch Processing Queue** with multi-video drop/import and optional auto-export) and two-column **Studio Editor** with native OS menus and in-app MKV/MP4/MOV playback + paused-state scrubbing via Qt FFmpeg Multimedia.
  - **First-run Quick Setup Wizard** and **Models Manager** with per-model disk usage and one-click uninstall.
  - **Full Subtitle Studio Editing**: Split at playhead, Merge with next, Insert/Delete cue, Global/From-Cue Time Shift, Find & Replace, Import existing `.srt`/`.vtt`/`.ass` files or extract embedded MKV subtitle tracks, interactive zoomable waveform with draggable cue edges, and keyboard shortcuts (`Space`, `←/→`, `⌘↑/⌘↓`, `⌘K`, `⌘⇧M`, `⌘F`, `⌘⇧T`, `⌘⇧L`).
  - Interactive spoken and target **language pickers** (chip + searchable dropdown — no manual comma-separated code typing).
  - **Confidence scoring & quick review**: Whisper cues compute weakest-content-word-weighted confidence scores so uncertain words are underlined inline and shown as clickable chips, with one-click **`Low conf`** and **`⚠ Warnings`** filters.
  - **Smooth editing**: silent, non-locking local SQLite autosave that preserves cursor position and focus while typing, plus persistent Undo/Redo.
  - **Speakers & Colors**: rename speakers and assign optional per-speaker subtitle colors (palette swatches or native color picker), previewed live on the video overlay and exported as named `[V4+ Styles]` in `.ass`.
  - **Smart export & Lossless Soft-Sub Mux**: pre-populated filenames (e.g. `<video>.es.srt`, `<video>.he.vtt`, `<video>.en-he.ass`), RTL Unicode BiDi punctuation handling for Hebrew/Arabic, round-trip verification, and **Mux into Video…** to losslessly embed toggleable soft-subtitle tracks into new `.mkv` or `.mp4` files (`-c copy`) without re-encoding or overwriting originals.

## Build and Run

Requires Rust stable, a C++17 toolchain, CMake, Qt 6.8+ (`qtbase`, `qtdeclarative`, `qtmultimedia`, `qtshadertools`), and FFmpeg/ffprobe. The desktop app does **not** require Python at runtime; helper build/packaging scripts use Python on the developer machine only.

### macOS (Apple Silicon)

```sh
brew install rust cmake qtbase qtdeclarative qtmultimedia qtshadertools ffmpeg sentencepiece
python3 scripts/build_native.py
python3 scripts/build_nemo.py
python3 scripts/fetch_bundled_models.py
# Optional but recommended for in-app MKV playback when Homebrew Qt ships only the Darwin backend:
python3 scripts/build_qt_media.py

SENTENCEPIECE_PREFIX=/opt/homebrew cargo build --release \
  -p subsgen-desktop -p subsgen-cli -p subsgen-worker \
  --features subsgen-worker/metal,subsgen-worker/translation
```

Run from the workspace root:

```sh
SUBSGEN_BUNDLED_MODELS="$PWD/.tools/bundled-models" \
SUBSGEN_NEMO_WORKER="$PWD/dist/SubsGen.app/Contents/MacOS/nemo-speech" \
target/release/subsgen-desktop
```

Notes for local development builds:
- `subsgen-desktop` automatically detects `.tools/qt-multimedia-build/share/qt/plugins/multimedia/libffmpegmediaplugin.dylib` and switches Qt Multimedia to the FFmpeg backend for MKV support.
- `crates/desktop/Info.plist` is embedded into the Mach-O `__TEXT,__info_plist` section (and `crates/desktop/resources/appicon.png` is applied at startup) so the macOS menu bar displays **SubsGen** with the app icon even when launching `target/release/subsgen-desktop` directly.
- `scripts/build_native.py` installs CTranslate2 and SentencePiece under `.tools/native`. Override external library locations with `SUBSGEN_NATIVE_PREFIX` and `SENTENCEPIECE_PREFIX`, or set `QMAKE` if your target Qt installation is not first on `PATH`.

### Windows and Linux

- **Windows:** Use the MSVC Rust target, Visual Studio 2022 C++ tools, CMake, Qt MSVC binaries, and FFmpeg. Run `scripts/build_native.py` from a Visual Studio developer shell, then build with `--features subsgen-worker/translation`. Keep native DLLs beside the worker or on `PATH`.
- **Linux:** Install a C++17 compiler, CMake, `libclang`, OpenMP, Qt 6 development packages, and FFmpeg, then build with `--features subsgen-worker/translation`.

### Headless Core / CLI Only

The default Cargo workspace builds the core library, CLI, and CPU transcription worker without Qt or CTranslate2:

```sh
cargo build
cargo run -p subsgen-cli -- --help
```

The default worker without the `translation` feature reports translation as unavailable; the UI never substitutes fake translation output.

## First Use

1. Use the **Quick Setup Wizard** (or open **Models**) to install a recognition model — for example **Whisper Turbo Q5** (all 99 languages, CoreML NPU + Metal GPU) or **Parakeet TDT v3** (fastest for 25 European languages) — plus **NLLB-200 600M** (or **M2M100 418M** / **MADLAD 3B**) for offline translation, and optionally **Speaker Diarization**.
2. Click **+ Open Video** (or drag and drop one or more videos anywhere onto the window — dropping multiple videos opens the **Batch Queue**), pick spoken & target languages, and click **Process** (or **Batch Queue…** to process multiple videos sequentially with optional auto-export).
3. Click **Process**. Completed windows and translation groups are checkpointed; cancelling preserves finished work and clicking **Process** resumes where you left off.
4. Click any subtitle cue to seek directly to it (even while paused). Edit text, timestamps, speakers, or language overrides — edits autosave silently in SQLite with full Undo/Redo across restarts.
5. Use **`Low conf · N`** to jump straight to uncertain Whisper recognition cues (highlighted in orange) and **`⚠ Warnings · N`** to review fast reading speed or long lines.
6. Use **Assign…** and **Names & Colors…** to label speakers and assign optional subtitle colors.
7. Click **Export…**, pick the language track, format (`.srt`, `.vtt`, or `.ass`), optional RTL BiDi fix, and bilingual mode, then choose **Export Subtitle…** or **Mux into Video…** (lossless `.mkv`/`.mp4` soft-subtitle track).

## Acceleration & Performance

| Hardware | Recognition (`subsgen-worker` / `nemo-speech`) | Translation (CTranslate2) |
| --- | --- | --- |
| Apple Silicon | `metal` (Metal GPU + CoreML ANE for Whisper; Metal GPU for Parakeet/Nemotron) | CPU (Accelerate / Ruy, 2 replicas by default) |
| Intel Mac | CPU | CPU |
| NVIDIA Windows/Linux | `cuda` | CUDA-enabled CTranslate2 |
| AMD/Intel Windows/Linux | `vulkan` | CPU |
| CPU-only | CPU | CPU |

### Pipeline Optimizations & Tuning

- **Whisper VAD span packing:** Silero VAD detects speech on the original timeline and packs spans into `<= 29.5s` batches separated by `600 ms` of silence (`120 ms` padding), reducing encoder invocations while mapping tokens back onto exact speech bounds.
- **CoreML Neural Engine (ANE):** On Apple Silicon, Whisper manifests automatically bundle the matching `*-encoder.mlmodelc.zip` archive so `whisper.cpp` offloads encoder inference to the ANE. Set `SUBSGEN_DISABLE_COREML_DOWNLOAD=1` to skip downloading CoreML encoders.
- **Concurrent ASR + Translation:** Multi-window videos with GPU/ANE recognition automatically stream finished sentence groups to a background CPU translation worker while ASR continues. Set `SUBSGEN_CONCURRENT_PIPELINE=0` to force sequential execution.
- **Translation decoding:** Defaults to `batch=32`, `2` CPU replicas (when `threads >= 4`), `beam_size=2`, `repetition_penalty=1.15`, and `no_repeat_ngram_size=3`.
- **Developer tuning environment variables:**
  - `SUBSGEN_TRANSLATION_BATCH=1..32` — groups per translation batch (default `32`)
  - `SUBSGEN_TRANSLATION_REPLICAS=1..4` — CPU CTranslate2 replicas (default `2` when `threads >= 4`)
  - `SUBSGEN_TRANSLATION_BEAM=1..4` — translation beam size (default `2`; set `1` for greedy speed)
  - `SUBSGEN_NEMO_CONCURRENCY=1..16` — concurrent chunks per shared `nemo-speech` batch
  - `SUBSGEN_FLASH_ATTENTION=0|1` — override Flash Attention (defaults on for Metal)
  - `SUBSGEN_CONCURRENT_PIPELINE=0|1` — enable/disable concurrent ASR + translation
- Each processing job writes a transcript-free `performance-latest.json` summary in its project cache directory.

**Auto** tries the applicable hardware backend and falls back to CPU on initialization/inference failure while retaining completed checkpoints. Explicit device selections report errors directly rather than silently switching devices.

## Command Line

```sh
subsgen doctor
subsgen models whisper turbo-q5          # tiny | small | small-q5 | small-q8 | turbo | turbo-q5 | turbo-q8
subsgen models nvidia parakeet-tdt       # nemotron | parakeet-tdt | parakeet-ctc | diarization
subsgen models translation nllb          # nllb | m2m100 | madlad
subsgen import video.mkv --source auto --targets es,he
subsgen history
subsgen process PROJECT_ID --asr-model whisper-turbo-q5 --translation-model nllb-200-600m --asr-device auto --translation-device cpu --threads 8
subsgen export PROJECT_ID subtitles.vtt --language es
subsgen export PROJECT_ID bilingual.ass --language he --bilingual
subsgen show PROJECT_ID
subsgen backup backup.sqlite3
```

Use `--data-dir DIR` or `SUBSGEN_DATA_DIR` for an isolated library. `models install manifest.json` installs a verified downloadable model package; `models register manifest.json DIRECTORY` verifies and copies a prepared offline package.

Executable overrides: `SUBSGEN_FFMPEG`, `SUBSGEN_FFPROBE`, `SUBSGEN_BUNDLED_MODELS`, `SUBSGEN_NEMO_WORKER`, `SUBSGEN_SUBSGEN_WORKER`, and `SUBSGEN_WORKER_CPU/METAL/CUDA/VULKAN`.

## Data and Recovery

The per-user application data directory holds `projects.sqlite3`, `models/`, `cache/`, and `settings.json`. Original media files are never modified or deleted. SQLite uses WAL mode and transactional savepoints; source revisions guard against stale worker writes. Model downloads resume from verified byte ranges and publish only after SHA-256 verification.

Local `diagnostics.jsonl` logs job IDs, stages, and outcomes without media paths, transcripts, or native error details (rotating at 2 MB). Nothing is uploaded automatically.

Changing or moving a source video requires **Relink source video…**. Clearing cache preserves edits and installed models. Re-transcribing archives the previous snapshot in cache and preserves manual translations for review.

## Packaging

```sh
python3 scripts/fetch_bundled_models.py
python3 scripts/build_qt_media.py
python3 scripts/package.py --qt-media-plugin \
  .tools/qt-multimedia-build/share/qt/plugins/multimedia/libffmpegmediaplugin.dylib
```

**The Qt FFmpeg multimedia plugin is mandatory for MKV playback.** Command-line FFmpeg binaries do not supply Qt playback support. `scripts/build_qt_media.py` builds a Qt-version-matched `libffmpegmediaplugin` without embedding a Python runtime. `scripts/package.py` bundles release binaries, FFmpeg/ffprobe, Silero VAD, `AppIcon.icns`, and the Qt FFmpeg plugin (use `--app-only` on macOS to skip DMG creation).

Signing and notarization read credentials strictly from environment variables: `SUBSGEN_SIGN_IDENTITY`, `SUBSGEN_NOTARY_PROFILE`, and `SUBSGEN_WINDOWS_CERT_THUMBPRINT`. Read [THIRD_PARTY.md](THIRD_PARTY.md) before redistributing native dependency binaries.

## Verification

```sh
cargo test -p subsgen-core -p subsgen-cli --locked
cargo test -p subsgen-core --test media -- --ignored
cargo clippy --workspace --all-targets --features subsgen-worker/metal,subsgen-worker/translation -- -D warnings
cargo fmt --all -- --check
```

Additional local harnesses:
- `scripts/benchmark_workers.py` — native translation throughput benchmarks
- `scripts/test_speech_gaps.py --device metal` — speech timing and gap preservation checks
- `scripts/acceptance_nemotron.py` — isolated NVIDIA `nemo-speech` acceptance checks
- `tests/playback/` — real Qt FFmpeg video-decode and seek regression harness for MP4 and MKV
- See [docs/validation.md](docs/validation.md) for measured validation records and release gates.
