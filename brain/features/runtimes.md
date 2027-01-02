# Runtime operations

Use `kiln list` for services and model IDs. Installed weights, a healthy container and a loaded model are separate states. Strata can remain healthy with the model idle. Its status command supplies the model ID, context and resident state. Ollama supplies the tags, quantization, disk size and [resident model data](https://docs.ollama.com/api/ps).

## Model memory

Hover over the bar icon for a snapshot of loaded local coding models. Hover again to refresh. Kiln shows a question mark for a missing reading and labels incomplete totals. A runtime that lists available models without reporting residency cannot supply this measurement. No model is loaded to collect a sample.

- Ollama reports total and GPU allocations through `/api/ps`. Kiln subtracts GPU bytes from the total for RAM. It ignores on-disk tag size. Aliases for the same port and model contribute at most one reading per metric, so one can supply a missing value for another.
- For a loaded Strata model Kiln sums resident memory of the engine processes identified by Docker. It matches their process IDs to NVIDIA compute allocations across devices inside that container. Shared mappings can affect resident memory. Missing process or GPU information leaves the corresponding value unknown. Optional probes stop 28 seconds into discovery so a slow measurement can still return the model list.
- Omarchy reports one live measurement per active model through `omarchy-models memory --json`. Kiln checks the status and then any cached recipe to distinguish RAM from VRAM. If needed, the first hover fetches recipe metadata. When neither source identifies the kind, the sample stays out of both totals. Native readings always leave at least one component unknown.

The CLI reports `ram` and `vram` in bytes when available in `kiln list --json`. The tooltip converts these to GiB. Profile budgets, catalog estimates, remote peers and unrelated GPU users are excluded.

## Models and GPU

| Operation | Command |
| --- | --- |
| Download or refresh a tag | `kiln pull ollama/NAME:TAG` |
| Build a custom model | `kiln create ollama/NAME:TAG PATH` |
| Quantize suitable source weights | `kiln create ollama/NAME:TAG PATH --quantize q4_0` |
| Preload for ten minutes | `kiln load ollama/NAME:TAG` |
| Release memory | `kiln unload ollama/NAME:TAG` |
| Load the configured Strata model | `kiln load strata/MODEL` |
| Release Strata memory between requests | `kiln unload strata/MODEL` |
| Delete a tag | `kiln remove ollama/NAME:TAG --yes` |
| Start or stop one existing container | `kiln start SERVICE` or `kiln stop SERVICE` |
| Stop the competing container and start the target | `kiln switch ollama` or `kiln switch strata` |
| Pause running GPU services and restore those same containers | `kiln gaming on` then `kiln gaming off` |

Use the exact Strata model ID from `kiln list`. Kiln refreshes the model state, sends the ID to Strata's `/v1/load` or `/v1/unload` endpoint and checks the returned ID and resident state. Retry a busy operation after the active requests finish. Unloading leaves the service running. The next request can reload the model.

Compose selects the Strata model at startup. [Add a model](add-model.md) can replace the selected variant and recreate Strata. Strata's `models remove` command forgets custom build settings and keeps the model files. Kiln offers no deletion action for this deployment. To prevent the model from loading again, stop Strata on the Services tab.

Service changes affect every client. Stopping Ollama can trigger a router's cloud fallback. No global gaming hooks are installed. GPU budgets are estimates, and idle unloading remains under the runtime's control. Switching is explicit. It does not stop unrelated applications. A failed start command attempts to restore the previous service.

For Compose Ollama, put deployment Modelfiles under `~/.config/kiln/models`. Keep experimental prompts and benchmarks in a separate workspace. Use an installed base tag as FROM, since paths inside a Modelfile refer to files inside the container. Store optional metadata in `~/.config/kiln/profiles.json`.

```json
{
  "ollama/example:latest": {
    "label": "Example",
    "modelfile": "Modelfile.example",
    "context": 8192,
    "vram_gib": 7.5,
    "ram_gib": 2
  }
}
```

A profile supplies defaults for display and client context. A reported live context takes precedence. Omit PATH from `kiln create` to select the profile's Modelfile. The operation can replace an existing tag.

## Clients

The terminal icon and the first keyboard action run a model. Choose OpenCode or Pi in **Settings** with the gear or comma key. Kiln saves this preference in `~/.config/kiln/harness`. A missing or unrecognized value selects OpenCode. Without a CLI snapshot, native sessions use Pi. This preference also applies to running, paired peers and leaves Omarchy's default agent unchanged.

Run waits for a successful load when a managed row advertises **Load**. The separate Load and Unload buttons only change residency. Other endpoints may load weights on the first request.

Bar launches pass `--app-id=org.omarchy.agent` to `omarchy-launch-terminal` for the same placement rules as Omarchy's Agents panel. The terminal helper chooses the working directory. Native Pi sessions already get that class through `omarchy-agent`.

OpenCode runs standalone with a temporary [custom provider](https://opencode.ai/docs/providers/). Pi receives a temporary extension. For both, a per-session loopback bridge accepts only authenticated chat completions for the selected model. The real base URL and provider credential stay out of agent configuration. The bridge closes with the client. Runtime support for tools, context size and streaming varies. An application's optional plugins and other integrations have their own network behavior.

The adopted Compose stack uses its LiteLLM container as the Python execution environment on the private network. The helper connects directly to Ollama or Strata using the internal service names. Requests bypass the alias router. Keep LiteLLM running for that network access. Strata credentials must be available as STRATA_API_KEY there. Open WebUI continues to use its configured router.

The [Rust HTTP transport](../../crates/kiln-core/src/wire.rs) connects to loopback directly with redirects and proxies disabled. Loopback sources use endpoints.json as shown in the [README](../../README.md#connect-runtimes). Supported kinds include ollama, lmstudio, llama.cpp, openai and the engines below. An optional key_env names an environment variable. Use a port serving /v1/models and /v1/chat/completions for compatible servers. Only Ollama offers tag management. The operator owns endpoint trust and any upstream routing. Conventional remote Ollama tags are filtered.

For native recipes use `kiln opencode omarchy/RECIPE` or `kiln pi omarchy/RECIPE`. Omarchy supplies the provider overlay and retains ownership of setup and pairing.

## Standalone Strata and Basalt

Use the API port of a server bound to loopback. Keep the Compose name `strata` reserved and choose a separate name such as `standalone` for kind `strata`. For upstream [Basalt](https://github.com/jesdga95/basalt/blob/main/docs/configuration/models.md) use kind `basalt`. [Basalt-RTX40](https://github.com/FahadAlAlawi/Basalt-RTX40) and [Basalt-Ada](https://github.com/KurrynDev13/Basalt-Ada) use `basalt-rtx40` and `basalt-ada`. These forks target Ada GPUs. [Basalt-Ampere](https://github.com/dunkman/Basalt-Ampere) uses `basalt-ampere`. For these manually registered endpoints Kiln leaves the server executable, GPU settings, model packs and speculative decoding to the operator.

Kiln reads `/v1/models` on demand. A positive reported context takes priority over endpoint and profile defaults. Starting, loading and failed entries, [Strata aliases](https://github.com/Niko1221/Strata/blob/main/docs/DETAILS.md) and image-only outputs are omitted. Rows with unknown residency or a parent model can launch a client without changing residency explicitly. For other rows, `kiln load ada/qwen4` or `kiln unload ada/qwen4` checks the current action and sends the exact ID to the matching control endpoint. The response must confirm the ID and state. Loading a model can displace another according to the server's own policy. Compose switching, gaming mode, image checks and model installation do not manage these servers.

## Memory and automatic tuning

[Memory readings](../../crates/kiln-core/src/memory.rs) happen only on a Launcher refresh. Kiln takes the main process of the managed unit and of each running GPU container, checks that its control group names that unit or container, then reads usage, swap, pressure and the lowest limit among its parents. A process on another Docker host does not match and is left out. At most one warning is reported per engine. System pressure is reported only when no engine explains it.

[Tuning](../../crates/kiln-core/src/studio/tune.rs) takes the fastest benchmark with the same GPU, engine, model and context. Otherwise it keeps INT8 up to 64k. Above that, Qwen4 on RTX40 streams INT8 up to 256k and Q4_0 beyond. Other packs use k8v4. The [GGUF path](../../crates/kiln-core/src/studio/llama.rs) halves the context until weights and cache fit in free VRAM. Launcher tunes an installed model with no saved settings. Starting still needs a review. See the [decision](../decisions/DEC-20270102-14d95f-memory-aware-launches.md), [unit tests](../../crates/kiln-core/src/tests.rs) and [lifecycle tests](../../tests/test_studio.py).

## Managed Basalt

[Studio](../../crates/kiln-core/src/studio.rs) checks NVIDIA GPU 0 on Linux x86-64. Compute capability 8.9 offers RTX40 then Ada, 8.0 and 8.6 each use their own Ampere build, and 12.0 uses upstream. These are compatibility defaults. They do not predict which build is faster. Keep [release and pack sizes and SHA-256 digests](../../crates/kiln-core/src/studio/assets.json) in sync with each publisher. The installer uses a staging directory, uv with the frozen lockfile and Basalt doctor. Installation checks an ephemeral port with `--port 0` so an unrelated service on 8080 cannot block it. Launch checks the selected port again. The private root is ~/.config/kiln/studio. The managed endpoint uses kiln-basalt and a private key file. [Transport](../../crates/kiln-core/src/wire.rs) checks the unit ID and key fingerprint independently before sending. New registrations store the fingerprint. For older registrations, discovery captures the existing key fingerprint in memory and preserves the original unit ID. Discovery never rewrites the registration or restarts the server. A restart expires old coding sessions. Startup waits up to three minutes for a live unit advertising the selected model. A failed launch stops its unit and clears the registration. Stop targets the unit recorded at start. Disconnect its chat apps first.

[Benchmarking](../../crates/kiln-core/src/studio/bench.rs) requests three temperature-zero streams with a synthetic prompt and a 128-token output limit each. The [launcher ranking](models.md#compact-launcher) uses the latest median per exact endpoint and model, matching the engine build for managed packs. Managed builds prefer a run matching the saved cache, context, speculation and reserves. New measurements identify GPU 0 by UUID. Older measurements fall back to its name. Results from other GPUs are ignored. The [benchmark tests](../../tests/test_studio.py) check that the identifier survives persistence. The median decode sample supplies the displayed token counts and first-token time. Decode speed uses completion tokens after the first divided by elapsed time between the first and last text or reasoning chunks. Chunk buffering affects these estimates. Error events, missing [DONE] terminators, missing usage and single bursts cannot produce a result. Interrupting startup or measurement with SIGINT or SIGTERM stops the trial before exit. The private history keeps 50 measurements. Automatic tuning starts and stops the server for INT8, K8V4 and FP16, then saves the fastest successful configuration by GPU UUID, build name and pack. It keeps context and memory reserves fixed. See the [simulated lifecycle](../../tests/test_studio.py).

[Pack discovery](../../crates/kiln-core/src/studio/packs.rs) merges the defaults and runtime `models.json` downloads with nonempty regular files in the private root. Symlinks to regular files are supported. Refresh skips individual entries with unreadable metadata, including symlink loops. Install and start check the selected file directly and report its errors without scanning unrelated files. A catalog entry wins a name collision. Only downloads have a pinned length and SHA-256. A local file is user-trusted. Review binds its device, inode, size and change time. The [tests](../../tests/test_studio.py) replace a same-size file between preview and apply and check that no engine starts.

## Managed llama.cpp

The [GGUF loader](../../crates/kiln-core/src/studio/llama.rs) uses a [release manifest](../../crates/kiln-core/src/studio/llama.json) for the CUDA runtime, server and bundled model components. It shares the managed slot, user service lifecycle, gaming lock and readiness checks with Basalt. The [runtime registry](../../crates/kiln-core/src/runtime.rs) exposes the selected alias and context at `kiln-llama`. An external llama.cpp endpoint stays independent. The [switch path](../../crates/kiln-core/src/studio/switch.rs) moves the slot between engines and restores the previous one after a failed load. The [library](../../crates/kiln-core/src/studio/library.rs) adds discovered models beside the bundled ones. The [local gateway](gateway.md) reads the same inventory and benchmark history. [Memory readings](../../crates/kiln-core/src/memory.rs) attribute VRAM to an engine only through its control group, and loading progress uses the same reading.

Refresh scans `studio/gguf` for single files and merges [multi-file definitions](../../README.md#run-ajax-with-llamacpp-and-odysseus). For a split GGUF, the first numbered file identifies the model and is the only shard passed to llama-server. Discovery and explicit definitions require every shard through the declared total, sum their sizes and include each identity in confirmation. A missing or unreadable shard hides the incomplete entry. Referenced components, mmproj prefixes and adapter filenames stay out of automatic discovery. Installation checks published hashes and refuses to overwrite a conflicting file. Discovery checks size. Launch confirmation binds local component metadata and the definition. A missing component blocks launch. The operator is responsible for matching local weights, LoRA, projector and MTP support. See [integration tests](../../tests/test_studio.py) and the [decision](../decisions/DEC-20270101-cd8fe0-agent-runtime.md).

## Qwen4 verification

The [launcher](../../Studio.qml) and [request validator](../../crates/kiln-core/src/studio.rs) offer a speculative window for Qwen4 on RTX40 and Ada. Omitted or null `spec` preserves the engine default, zero passes `--spec 0` and 2, 4 or 8 request that width. The pack supplies the drafter. Basalt controls verification, acceptance and fallback. The exact window can change with prompt lookup. Benchmarks retain the requested settings.

On RTX40, Qwen4 also supports Q4_0 and, above 32k, streamed INT8 or Q4_0. Streaming sets `--kv-resident 32768`. Reducing the context to 32k or below restores the corresponding resident format. The existing three-format comparison remains unchanged. See [launcher checks](../../tests/qml/drive.qml) and [argument checks](../../tests/test_studio.py).

Kiln always starts the published Basalt executable. An old verifier preference has no effect on future starts. Existing sessions remain discoverable and stoppable. See the [decision](../decisions/DEC-20261230-2f0a4e-stock-model-discovery.md) and [session tests](../../tests/test_studio.py).

## Sources

[Runtime inventory](../../crates/kiln-core/src/runtime.rs), [runtime tests](../../tests/test_binary.py), [transport](../../crates/kiln-core/helpers/wire.py), [client sessions](../../crates/kiln-core/src/clients.rs), [helper tests](../../tests/test_helpers.py), [model rows](../../Models.js)
