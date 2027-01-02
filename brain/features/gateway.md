# Local gateway

The [gateway](../../crates/kiln-core/src/gateway.rs) gives every app on this computer one OpenAI-compatible address. Turn it on under **API for apps** in [Launcher](../../Studio.qml). Kiln writes a systemd user service, so it also starts at login. It listens on `127.0.0.1` only and every request needs the key.

## Automatic choice

`kiln/auto` ranks the models in `kiln list`. The [ranking](../../crates/kiln-core/src/gateway/learn.rs) first drops models whose known context cannot hold the request. It then estimates the time for a typical answer from loading, prompt and output speed, and adds what it learned for this kind of request.

| Signal | Effect |
| --- | --- |
| Measured answers and local benchmarks | Speed and loading time |
| An app or user names a model | A small preference for it |
| The same question again right after an automatic answer | A small penalty for that model |
| `kiln gateway prefer` or `avoid` | A strong preference or penalty |
| A request fails | Lower reliability, then the next best model answers |
| The same conversation continues | The current model is favored |

Unknown speeds use the median of known ones. The reply carries `x-kiln-model` and `x-kiln-reason`. Launcher explains the last choice.

Ollama and Strata load a model on request. **Switch engines when needed** also lets a request replace the managed engine through the [switch path](../architecture/deployment.md#switching-engines). It waits for gateway answers in progress. The model it starts stays in place until its answer is done, so two requests cannot replace each other's model. A stopped model counts with the context from its saved or tuned profile, the same one it will start with. It cannot see coding sessions, which end. Gaming mode blocks it.

Automatic choice skips endpoints of kind `openai`, because such a port can proxy a remote service. They still answer when an app names them. A service started at login lacks shell variables, so an endpoint with `key_env` needs its variable in the systemd user environment.

## Abilities

[Local abilities](abilities.md) add embeddings, transcription and speech to the same address and key.

`kiln/knowledge` makes the same automatic choice after adding [passages and memories](knowledge.md) to the last message. The `x-kiln-passages` header counts the passages.

## Stored data

`~/.config/kiln/gateway` holds the key, settings, counts and speeds per model, and the last model with its reason. Messages are neither stored nor logged. Indexed passages live in their [own folder](knowledge.md#stored-data). Conversation fingerprints stay in memory. `kiln gateway forget` clears what Kiln learned.

## Limits

Coding sessions from Kiln keep their [own temporary bridge](runtimes.md) to one explicit model. Containers cannot reach the loopback address. Dedicated chat apps keep their private relay.

## Sources

[Service](../../crates/kiln-core/src/gateway.rs), [ranking](../../crates/kiln-core/src/gateway/learn.rs), [integration tests](../../tests/test_gateway.py), [unit tests](../../crates/kiln-core/src/tests.rs), [decision](../decisions/DEC-20270102-1c3372-local-gateway.md)
