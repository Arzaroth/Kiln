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

- Embeddings and transcription each start a [background process](../../crates/kiln-core/src/resident.rs) that listens on a private socket and stops after ten minutes without requests. If it dies, the next request starts it again.
- Embeddings use about 1.2 GiB of RAM. A passage can hold about 2,000 tokens.
- Transcription uses about 0.4 GiB of RAM. It reads WAV, MP3, FLAC and Ogg Vorbis directly. With FFmpeg installed it also reads phone and browser recordings. FFmpeg stops at 500 MB of decoded audio, a little over four hours, and Kiln refuses longer recordings. Kiln streams the file to Whisper and never holds the decoded audio in its own memory. Whisper detects the language unless the app sends one. Replies can be JSON, text, SRT or VTT.
- Speech has ten voices under the names OpenAI uses and covers 30 languages. Kiln detects the language of the text. Apps can send `language` to override it. MP3 and other compressed formats need FFmpeg. Without it, apps that name no format get WAV.

Audio stays in a private temporary folder for the length of a request. Text never appears in process arguments, which other accounts on the computer can read. Whisper gets recordings and prompts over its socket. For speech, Kiln starts [a second copy of itself](../../crates/kiln-core/src/gateway/voice.rs), sends it the text over standard input and calls the sherpa-onnx library from there. A crash in that library ends one request and leaves the gateway running.

[Documents and memories](knowledge.md) use the same embedding process.

Abilities do not appear in `/v1/models`, because chat apps would offer them as chat models.

## Tool router

The fourth entry of the catalog is the router that picks tools for Ajax in Odysseus. Launcher offers it next to Odysseus and not under **API for apps**, and the gateway has no endpoint for it. [Installation](../../crates/kiln-core/src/studio/router.rs) fetches one commit of the Jeff server, installs the packages from its lock file, and checks the base model and both adapters by SHA-256. It then asks for one decision, because the first one compiles GPU code for about 30 seconds and Odysseus waits 30 at most. The compiled code stays in the router's folder.

The [Odysseus link](../../crates/kiln-core/src/studio/front.rs) starts the router on a private socket at the first decision. Starting takes about 8 seconds, later decisions about 50 ms. It stops after ten minutes without one, when the link stops and within seconds of gaming mode or of turning it off, even while it starts or decides. Running and waiting decisions then fail. An entry under `routers` in `models.json` takes priority.

## Sources

[Endpoints](../../crates/kiln-core/src/gateway/abilities.rs), [speech process](../../crates/kiln-core/src/gateway/voice.rs), [background processes](../../crates/kiln-core/src/resident.rs), [installation](../../crates/kiln-core/src/studio/abilities.rs), [tests](../../tests/test_abilities.py), [abilities decision](../decisions/DEC-20270102-5e64a8-local-abilities.md), [router decision](../decisions/DEC-20270102-af2528-managed-tool-router.md)
