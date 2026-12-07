# Development validation

This is an implemented development build, not a certified cross-platform release. Validation recorded on September 23, 2026, on an Apple Silicon Mac running macOS 26.6.1.

## Language selection in 0.1.3 (September 24)

### Performance update 0.1.5 (September 24)

On the M1 Pro (8 performance/2 efficiency CPU cores, 16 GPU cores, 32 GB RAM), compared native M2M100 inference on 32 short English inputs translated to Spanish with eight CPU threads. These are local microbenchmarks, not whole-film speed promises; other desktop applications were running.

| Configuration | Cold run | Two warm runs |
|---|---:|---:|
| Previous worker, sequential inputs | 30.683 s | 35.945 / 30.119 s |
| True batch of 32, one replica | 5.625 s | 5.056 / 4.103 s |
| Batch of 32, two replicas × four threads | 4.589 s | 3.070 / 3.371 s |
| Batch of 32, four replicas × two threads | 5.231 s | 3.047 / 3.100 s |
| Default batches of eight, one replica | 10.621 s | 7.722 / 8.758 s |
| Batches of eight, two replicas × four threads | 13.856 s | 8.679 / 11.009 s |

All 32 outputs in each batch-of-32 configuration matched the previous worker's outputs exactly. The smaller default batch bounds memory and cancellation latency; multiple replicas remain opt-in. Some small-batch trials overlapped the initial GPU validation, so the replica comparison needs repetition on an idle machine before selecting a new default.

An isolated public speech fixture (two inference requests, each containing two copies of an 11-second recording plus leading/intermediate/trailing silence) with Whisper Turbo/Metal took 20.820 s with Flash Attention off and 15.240 s on, including model loading. Cue timings matched and the silence-gap/repeated-state checks passed. Flash Attention is enabled by default only for Metal; other GPU backends have not been hardware-validated here. Whisper's temperature fallback can change a short phrase across state reuse, so repeated-state tests check timestamp stability within 100 ms rather than byte-identical text.

All 21 core tests including FFmpeg integration passed, as did native workspace Clippy. Full acceptance passed real ASR, Spanish/Chinese/Arabic translation, exact English source copying, ten verified exports, manual-edit preservation, undo/redo, backup, resume, cancellation, and failed-accelerator CPU fallback. No user project was reprocessed. Simultaneous transcription/translation and Core ML/ANE remain disabled; this release keeps the one-model memory limit.

Dropdown contrast follow-up in 0.1.4: all twelve selectors use a shared delegate with explicit foreground/background pairs for hover, press, and keyboard highlight. Highlighted text contrast is 10.96:1; ordinary option contrast is 14.02:1. The release build passed, QML loaded in an offscreen startup check, and the packaged settings dropdown was visually inspected with a highlighted option. Updated the existing app bundle and verified its signature; no additional DMG was generated.

Built and packaged the desktop with independent Preview subtitles and Export language selectors. Verified against the existing English/Chinese project: choosing Chinese updated the overlay and cue editor; export retained its independent original/English selection. Selecting Chinese for export opened a save dialog titled “Export Chinese (zh) subtitles” while preview remained original English. The controls use readable language names, expose bilingual preview separately from bilingual ASS export, and explain missing translations. Export readiness checks match the core's missing-cue/stale-track rules, including valid empty cues. The bundle passed strict code-signature verification.

## Playback correction in 0.1.1

### Follow-up fixes in 0.1.2

- Added explicit audio output/track selection, volume and mute. The expanded Qt playback harness requires an actual default output device and decoded audio buffers. Run outside the sandbox against the user's HEVC/AAC 5.1 MKV, it selected MacBook Pro Speakers, decoded audio/video, and successfully sought. This confirms routing/decoding, not a subjective listening test.
- Bundled checksum-pinned Silero VAD 6.2. Recognition operates on separate speech spans, mapped to their original PCM times; it no longer extends a cue across detected silence. A real CPU Whisper tiny test with three seconds of leading silence, two speech recordings separated by four seconds of silence, and three seconds of trailing silence produced eight cues without covering those gaps.
- All 19 core tests passed, including a new preflight regression proving missing recognition/translation models produce zero jobs before extraction, plus speech-boundary/audio-offset coverage and the existing project-deletion/source-preservation test. Native workspace Clippy passed.
- Real ASR and Spanish/Chinese/Arabic translation, eight subtitle export round trips, resume without inference, manual edit retention, undo/redo, backup, cancellation/restart, and failed-accelerator CPU fallback passed. The short speech fixture took 20.27 seconds; cancellation returned in 0.13 seconds in this run.
- Previous project cues are deliberately preserved. The new Re-transcribe action regenerates them with speech detection; it saves the prior snapshot in project cache, retains matching manual translations for review, and resets undo history. Existing incorrect timing is not repaired merely by reopening a project.
- Reopened the packaged GUI with the existing film project: volume responded, audio track 1 and MacBook Pro Speakers were selectable, and playback advanced. Verified the Delete dialog's separate cache/export options without deleting the user's project. The preflight dialog blocked the existing unsupported `ch` target and suggested `zh`; no processing job started. Left the film paused with speaker output selected and volume at 50%.
- Repeated the full real-model acceptance suite using only the packaged executables and their bundled VAD discovery, without a development model-path override: all six acceptance groups passed (28.26-second processing fixture, 0.13-second cancellation). Strict bundle signature verification passed; generated `SubsGen-0.1.2-arm64.dmg` SHA-256: `6747ff7ce6d10dbdfd478b31013567bb38d1295b98b9442c4caae424a1903427`.

The 0.1.0 package's MP4 smoke test missed an important dependency: Homebrew Qt shipped only the native macOS multimedia plugin. Bundled FFmpeg command-line tools could inspect MKV, but the Qt player could not open it. Version 0.1.1 includes the matching Qt 6.11.2 FFmpeg playback plugin, explicitly requests that backend, rejects missing plugins during packaging, and removes development-machine library search paths.

A real Qt regression harness reproduced the old failure and, with the corrected plugin, decoded a 96-minute 1920×1036 HEVC/AAC 5.1 MKV and sought to 30 seconds. The test checks decoded frames, audio-track availability and duration. The sandbox run used software video decode and had no audio output device; audible output and hardware video decode are separate checks. The source video was not converted or modified.

The corrected packaged app was then reopened through Launch Services with the existing project. The UI showed the full duration, played decoded video, and sought successfully to a later frame. It was left paused after verification. The bundle passed strict signature verification.

## Implemented and exercised

- Rust core, CLI, supervised persistent inference workers, CXX-Qt desktop, native Whisper/Metal, native CTranslate2/SentencePiece CPU translation, SQLite WAL persistence, model downloader and verified SRT/ASS exporters compile locally.
- Real multilingual Whisper **tiny** recognition on Metal and CPU, plus M2M100 418M translations to Spanish, Chinese and Arabic. No mocked inference or Python inference service is involved.
- A 13.36-second public JFK speech video produced two cues and three translation tracks in **18.09 seconds** with a four-thread budget. This is a warm-machine smoke measurement, not a performance guarantee or accuracy benchmark.
- Eight source/translated SRT and bilingual ASS exports were read back and compared before publication. Existing destinations were protected from overwriting.
- Reopening and resuming a completed project succeeded with worker paths deliberately unavailable, demonstrating that it did not repeat recognition or translation.
- Manual Spanish edits survived source changes and were marked stale. Undo/redo and SQLite backup succeeded across separate CLI invocations.
- Cancellation during recognition returned in **3.05 seconds**, and the project resumed successfully on CPU. The supervisor's three-second cooperative deadline provides a bound before termination.
- An unavailable accelerator worker triggered an explicit CPU fallback message and completed recognition.
- An 80-second repeated speech fixture exercised multiple windows and a persistent worker. A later FFmpeg regression test verifies packet gaps remain silence in extracted audio rather than shifting subtitle timing.
- GUI playback, seeking, source editing and autosave were exercised through macOS accessibility/UI control during development.
- The final ad-hoc signed 172 MB app bundle passed native dependency and strict signature checks and opened through Launch Services. Its bundled CLI reported CPU/Metal recognition and CPU translation with Homebrew removed from PATH.
- The complete acceptance harness passed again using the **bundled executables**: 35.83 seconds for recognition plus three translations, 0.67-second cancellation, all eight export round trips, completed-job resume without inference, and simulated accelerator-failure recovery. Timing varies with caching and other host activity.
- The release editor visibly retained an autosaved source correction, rendered Arabic in the editor and overlay, showed stale-translation review controls, and offered only detected CPU/Metal recognition and CPU translation devices.

The opt-in integration harness is `scripts/acceptance.py`. It takes a local speech video and already installed tiny/M2M100 packages, creates an isolated library, and does not download models. The run's report and eight subtitle files are under `.local/acceptance-native/` on this development machine; those local fixtures are intentionally excluded from Git.

## Automated coverage

All **17 core tests passed**, including the two FFmpeg integration tests. Full-workspace Clippy with Metal/translation features and `-D warnings` passed, as did Rust formatting checks. SentencePiece 0.2.2 emits upstream C++ deprecation warnings for the compatibility API used by the native bridge; these are not Rust diagnostics or build failures.

Core tests cover Unicode/CJK wrapping, SRT/ASS round trips and centisecond precision, timestamp overflow, overlap reconciliation, manifest path validation, media offsets and discontinuities, Unicode file paths, missing audio, stale result rejection, transaction rollback, grouped translation invalidation, manual translation independence, undo/redo persistence, processing locks, transcript-free diagnostic logging, cache/source preservation, WAL backup, and schema migration backups.

Run:

```sh
cargo test -p subsgen-core -- --include-ignored
SENTENCEPIECE_PREFIX=/opt/homebrew cargo clippy --workspace --all-targets \
  --features subsgen-worker/metal,subsgen-worker/translation -- -D warnings
cargo fmt --all -- --check
python3 scripts/acceptance.py --models PATH_TO_INSTALLED_MODELS \
  --video PATH_TO_SPEECH_VIDEO --output NEW_TEST_DIRECTORY
```

FFmpeg is required for the ignored media integration tests. The full native Clippy command requires the translation libraries and Qt; omit Metal on other platforms.

## Release gates still open

| Area | Remaining validation |
| --- | --- |
| Windows/Linux | CI definitions and packaging scripts exist; builds, installers, multimedia playback and clean-machine tests have not been run on these systems in this session. |
| Other GPUs | CUDA and Vulkan build features/worker selection are implemented, but no NVIDIA, AMD or Intel GPU hardware was available for validation. |
| macOS minimum | Product target remains macOS 13. The local Homebrew FFmpeg binary requires macOS 26; the packager derives the actual bundle minimum from native dependencies. Rebuild/select dependencies for macOS 13 before claiming that minimum. Intel Mac remains untested. |
| Publisher signing | Local builds are ad-hoc signed. Developer ID/notarization and Windows signing require publisher credentials. |
| Model quality | Whisper small/turbo and optional MADLAD adapters/manifests are implemented, but these larger weights have not been exercised. Exact tokenizer/conversion parity against original model implementations remains a release gate. |
| Language acceptance | Spanish/Chinese/Arabic translations and UTF-8 exports passed smoke checks. Non-English/mixed-language speech accuracy and native-speaker review have not been completed. |
| Performance | Two-hour media, minimum-memory hardware, sustained RAM/VRAM measurements, and editor responsiveness under all hardware tiers remain unmeasured. |
| Fault matrix | Cancellation, failed accelerator startup, stale revisions and migration recovery are covered. Interrupted HTTP downloads, actual full disks, every worker termination stage and full offline clean-machine installation need further system tests. |
| Redistribution | Gather exact dependency license texts and corresponding source/relinking materials before public distribution. The local FFmpeg build includes GPL components. |

The editor preserves manual translations that overlap replacement cues and stores the complete prior snapshot before range reprocessing. If recognition produces no replacement cue for an old manual translation, that text is recoverable from the prior snapshot/Undo; there is not yet a dedicated orphaned-edit review panel. Translation redistribution is heuristic and should be reviewed before export.

No accounts, cloud synchronization, live captioning, diarization, burn-in, video re-encoding or automatic telemetry are implemented.

## Nemotron update 0.1.6 (September 24)

Native NVIDIA NeMo-Speech.cpp is pinned to `97a15afa5caa9bce5baaa86c1184103877af4101`, with a small thread-budget patch. Both Q8 GGUF model hashes match pinned official NVIDIA artifacts. No Python is needed by the shipped application.

Real Nemotron 3.5 ASR and Nemotron 3 Diarization ran on CPU and Metal. The isolated 32-second English speech fixture with leading, intervening, and trailing silence passed full Metal processing in 4.57 seconds, including loading both models. It produced ten timed cues and one speaker. Rename, Unicode labels, manual assignment removal, reopen, undo/redo, checkpoint resume with an unusable inference executable, verified SRT/ASS exports, language preflight, cancellation (0.03 s), and retry passed. This short cold-run result is not a long-form performance estimate. See `.local/acceptance-nemotron-v5/report.json` and `scripts/acceptance_nemotron.py`.

On the upstream 60-second AMI meeting fixture, CPU diarization returned 25 turns and three speaker IDs; its reference has four speakers. This is execution validation, not a claim of perfect speaker separation. Users can correct cue assignments and rename speakers. The app preserves simultaneous speaker IDs when turns overlap.

Nemotron's automatic language tags were absent on the long-pause fixture, so this integration requires explicit source-language selection before ASR. Whisper still supports Auto. Unsupported languages are blocked before starting a job. Recognition checkpoints use bounded five-minute windows; an interrupted whole-recording diarization pass must restart. Two-hour inference, Windows/Linux packages, CUDA/Vulkan execution, and diarization accuracy across target languages remain unvalidated.

SQLite schema v3 adds speakers and speaker analysis, with a pre-migration database backup. Legacy cue/settings JSON defaults preserve compatibility. Core tests cover migration, speaker metadata, manual overrides, undo/redo, overlapping turns, timestamp offsets, missing word timestamps, and source-language range boundaries. Export format remains unchanged: speaker names are shown in the preview, not injected into exported subtitle text.

The rebuilt 0.1.6 macOS bundle passed the same real-model Nemotron acceptance (24.39 s for the cold packaged run) and the existing Whisper/M2M100 regression suite: English source-copy, Spanish/Chinese/Arabic translation, ten exports, manual edits, undo/redo, backup, cancellation/restart, and failed-accelerator CPU recovery. All 26 core tests including FFmpeg integration pass, and native workspace Clippy completes with Rust warnings denied. The bundle is ad-hoc signed and dependency closure checked; these Homebrew dependencies require macOS 26+, so this is not a macOS 13-compatible release.

Desktop UI verification passed model selection, speaker naming across all cues, and per-cue assignment autosave. The saved database was reopened through the CLI to verify both edits, and the temporary UI project/cache were removed. Existing user films were not reprocessed. Both verified weights were installed into the user model store using hard links to avoid duplicate storage.
