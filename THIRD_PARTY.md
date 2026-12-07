# Third-party components

SubsGen links to native libraries and downloads model weights. The release packager must include the license texts and notices for the exact binaries distributed; this inventory does not replace those texts.

| Component | Purpose | Upstream license |
| --- | --- | --- |
| Qt Quick, QML, Multimedia | Desktop UI and playback | LGPLv3/GPL/commercial; check each distributed module |
| CXX-Qt and CXX | Rust/native interoperation | MIT or Apache-2.0 |
| whisper.cpp / ggml | Speech recognition | MIT |
| whisper-rs | Rust speech bindings | Unlicense |
| CTranslate2 | Translation inference | MIT |
| SentencePiece | Tokenization | Apache-2.0 |
| FFmpeg | Media tools and Qt playback backend | LGPL or GPL depending on build configuration |
| SQLite | Local project database | Public domain |
| NVIDIA NeMo-Speech.cpp | Native ASR and speaker diarization | NVIDIA Apache-2.0; bundled LICENSE, NOTICE and dependency notices |
| Nemotron 3.5 ASR / Nemotron 3 Diarization weights | Recognition / speaker turns | NVIDIA Open Model License (OpenMDW-1.1); pinned manifests in packaging/catalog |
| Whisper weights | Speech recognition | MIT |
| Silero VAD 6.2 weights | Speech boundaries and silence detection | MIT; bundled license in `packaging/models/silero-vad/LICENSE` |
| M2M100 weights | Translation | MIT |
| MADLAD-400 weights | Translation | Apache-2.0 |

The default M2M100 download is the community conversion `michaelfeil/ct2fast-m2m100_418M` at commit `06bd83294674f3737eb929e501aa5beafaa229d8`. The optional MADLAD conversion is `Heng666/madlad400-3b-mt-ct2-int8`; its immutable revision and checksums are captured before installation. The original model authors are Meta and Google respectively. Downloaded manifests preserve revision, license, size, and checksum information.

Development on this Mac uses Homebrew FFmpeg with GPL-enabled components. Do not label a package built from it as LGPL-only. Distribution also requires the appropriate source/relinking materials and notices for the selected dependency builds. Signing and notarization use publisher-owned credentials supplied to the packaging script.
