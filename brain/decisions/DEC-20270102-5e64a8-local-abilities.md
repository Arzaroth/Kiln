# DEC-20270102-5e64a8 Local abilities

**Kind** Rule

**Status** active

**Who** The user asked for local embeddings, speech recognition and speech synthesis behind an OpenAI-compatible API. The agent chose the programs, models, limits and on-demand design.

**When** 2027-01-02

**What** The gateway serves `/v1/embeddings`, `/v1/audio/transcriptions` and `/v1/audio/speech` once the user turns each ability on. Kiln downloads pinned native builds of llama.cpp, whisper.cpp and sherpa-onnx with Qwen3 Embedding 0.6B, Whisper small and Supertonic 3, and checks every digest. They run on the processor. The embedding and transcription models start on the first request, listen on a socket in a private temporary folder and stop after ten minutes without use. Speech runs in a Kiln child process per request that reads the text from standard input and calls the sherpa-onnx library. Recordings and speech share a limit of two jobs. No text from a request goes into process arguments. FFmpeg is optional, reads a fixed list of audio containers and only local files. Its output stops at 500 MB, because a small compressed upload can decode to gigabytes, and Kiln refuses a recording that reaches the limit. Kiln detects the language of spoken text and falls back to the system language. Abilities live in folders named after their catalog digest, and removal deletes only such folders.

**Why** A chat model already fills most graphics cards. Short jobs on the processor leave it alone and free their memory when idle. A socket needs no port or second key. Any local account can read process arguments, and the whisper.cpp and sherpa-onnx command line tools accept text nowhere else. The child process keeps a crash in the library away from the gateway. Whisper small transcribed a seven second French recording in 4 seconds here, against 17 for Whisper large v3 turbo, with the same words. Qwen3 Embedding separated relevant passages from unrelated ones more clearly than EmbeddingGemma 2 in a small French and English check. Kokoro lost its French pronunciation in the current sherpa-onnx, while Supertonic read it correctly.

**Where** `crates/kiln-core/src/studio/abilities.rs`, `crates/kiln-core/src/studio/abilities.json` and `crates/kiln-core/src/gateway/abilities.rs`. `crates/kiln-core/src/resident.rs` runs the models on demand and `crates/kiln-core/src/lib.rs` declares it. `crates/kiln-core/src/gateway/voice.rs` declares the library types and checks their layout at build time. `crates/kiln/src/main.rs` adds its command. `crates/kiln-core/src/gateway.rs#serve` routes the endpoints, `crates/kiln-core/src/studio.rs` reviews each change and `Studio.qml#manageApi` offers them. `crates/kiln-core/Cargo.toml` and `Cargo.lock` add form uploads, language detection and library loading. `i18n/en.json` and `i18n/fr.json` hold the labels.

**Tests** `tests/test_abilities.py` covers installation, replacement, removal, access, restarts, formats, refused input and process arguments. `tests/voice.c` stands in for the speech library and `tests/test_studio.py` simulates the downloads. `tests/qml/drive.qml` covers the review.

**Evidence** User request in the Kiln session on 2027-01-02. Measurements on a Ryzen desktop with 16 threads the same day. [Supertonic model card](https://huggingface.co/Supertone/supertonic-3) states the OpenRAIL-M license.

**Revisit** Compare the types in `voice.rs` with the library header on every sherpa-onnx update. Offer larger speech models when whisper.cpp publishes Linux builds with GPU support.
