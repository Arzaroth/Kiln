# DEC-20270102-5e64a8 Local abilities

**Kind** Rule

**Status** active

**Who** The user asked for local embeddings, speech recognition and speech synthesis behind an OpenAI-compatible API. The agent chose the programs, models, limits and on-demand design.

**When** 2027-01-02

**What** The gateway serves `/v1/embeddings`, `/v1/audio/transcriptions` and `/v1/audio/speech` once the user turns each ability on. Kiln downloads pinned native builds of llama.cpp, whisper.cpp and sherpa-onnx with Qwen3 Embedding 0.6B, Whisper small and Supertonic 3, and checks every digest. They run on the processor. The embedding model starts on the first request, listens on a socket in a private temporary folder and stops after ten minutes without use. Speech programs run once per request, two at most at a time. FFmpeg is optional, reads a fixed list of audio containers and only local files. Spoken text always follows a space so it cannot become an option. Kiln detects its language and falls back to the system language. Abilities live in folders named after their catalog digest, and removal deletes only such folders.

**Why** A chat model already fills most graphics cards. Short jobs on the processor leave it alone and use no memory between requests. A socket needs no port or second key. Whisper small transcribed a seven second French recording in 4 seconds here, against 17 for Whisper large v3 turbo, with the same words. Qwen3 Embedding separated relevant passages from unrelated ones more clearly than EmbeddingGemma 2 in a small French and English check. Kokoro lost its French pronunciation in the current sherpa-onnx, while Supertonic read it correctly.

**Where** `crates/kiln-core/src/studio/abilities.rs`, `crates/kiln-core/src/studio/abilities.json` and `crates/kiln-core/src/gateway/abilities.rs`. `crates/kiln-core/src/gateway.rs#serve` routes the endpoints, `crates/kiln-core/src/studio.rs` reviews each change and `Studio.qml#manageApi` offers them. `crates/kiln-core/Cargo.toml` and `Cargo.lock` add form uploads and language detection. `i18n/en.json` and `i18n/fr.json` hold the labels.

**Tests** `tests/test_abilities.py` covers installation, replacement, removal, access, restarts, formats and refused input. `tests/test_studio.py` simulates the downloads. `tests/qml/drive.qml` covers the review.

**Evidence** User request in the Kiln session on 2027-01-02. Measurements on a Ryzen desktop with 16 threads the same day. [Supertonic model card](https://huggingface.co/Supertone/supertonic-3) states the OpenRAIL-M license.

**Revisit** Offer larger speech models when whisper.cpp publishes Linux builds with GPU support.
