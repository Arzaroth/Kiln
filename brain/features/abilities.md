# Local abilities

Under **API for apps**, [Launcher](../../Studio.qml) can add three abilities to the [local gateway](gateway.md). Each one is a separate reviewed download. They run on the processor and leave the GPU to the chat model.

| Ability | Endpoint | Program and model | Download |
| --- | --- | --- | --- |
| Semantic search | `/v1/embeddings` | llama.cpp, Qwen3 Embedding 0.6B | 0.62 GiB |
| Speech to text | `/v1/audio/transcriptions` | whisper.cpp, Whisper small | 0.19 GiB |
| Text to speech | `/v1/audio/speech` | sherpa-onnx, Supertonic 3 | 0.16 GiB |

The [catalog](../../crates/kiln-core/src/studio/abilities.json) pins each file by size and SHA-256 for x86-64 and ARM64. [Installation](../../crates/kiln-core/src/studio/abilities.rs) unpacks into a staging folder and moves it into place at the end, so an interrupted download leaves nothing half installed. Turning an ability off deletes its files.

## Requests

The [endpoints](../../crates/kiln-core/src/gateway/abilities.rs) accept any model name.

- Embeddings start a llama.cpp process that listens on a private socket. It uses about 1.2 GiB of RAM and stops after ten minutes without requests. A passage can hold about 2,000 tokens. If the process dies, the next request starts it again.
- Transcription reads WAV, MP3, FLAC and Ogg Vorbis directly. With FFmpeg installed it also reads phone and browser recordings. It detects the language unless the app sends one. Replies can be JSON, text, SRT or VTT.
- Speech has ten voices under the names OpenAI uses and covers 30 languages. Kiln detects the language of the text. Apps can send `language` to override it. MP3 and other compressed formats need FFmpeg. Without it, apps that name no format get WAV.

Audio and text stay in a private temporary folder for the length of a request. While speech is being made, other programs of the same user can see the text in the process list.

Abilities do not appear in `/v1/models`, because chat apps would offer them as chat models.

## Sources

[Endpoints](../../crates/kiln-core/src/gateway/abilities.rs), [installation](../../crates/kiln-core/src/studio/abilities.rs), [tests](../../tests/test_abilities.py), [decision](../decisions/DEC-20270102-5e64a8-local-abilities.md)
