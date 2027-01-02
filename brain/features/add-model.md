# Add a model

Open Kiln and choose **+ Add model** or press **+**. The runtime button cycles through running Ollama endpoints and the managed Strata service. Compose runtimes need LiteLLM running for access to their private network. The Omarchy tab keeps its own native setup workflow.

## Sources and variants

- **Ollama** searches the public library. Choose a model, then a size or quantization tag. The preview checks the registry manifest for local weights and includes associated layers in the download size. Searches and tag enumeration depend on the layout of the public library pages.
- **Hugging Face** searches public GGUF repositories. Choose a single top-level GGUF filename. Kiln checks its manifest and asks Ollama to pull the corresponding `hf.co/owner/repository:filename.gguf` tag. Split files, vision projectors and gated or private downloads are outside this picker.
- **GGUF** accepts an absolute path or a path starting with `~/` and a destination tag. The CLI hashes the file, uploads it to the selected Ollama endpoint and creates a model referencing that digest. Only send files to a trusted runtime.
- **Modelfile** uses Compose Ollama. Supply a trusted file up to 1 MiB with one FROM tag already installed there. Local adapter paths are unsupported. Import raw weights through GGUF first.
- **Strata** searches the installed container's catalog of offered families and variants. A replacement changes FAMILY, MODEL, CONTEXT and PRESET and recreates that service. Each model gets its own preset because Strata refuses to reuse the saved launch of another model. It can download weights, interrupt clients and invalidate existing aliases. Check `kiln routes` for fallback behavior. The previous model files remain in the volume. Mounted MODEL_PATH and GGUF_DIR configurations need manual management.

Public searches send your query to the selected provider. Selecting a variant fetches public metadata and sometimes the start of the weight file, which the provider can serve from its storage host. Local imports and browsing Strata use no public catalog requests from Kiln. Install requires a separate confirmation with Cancel selected first. A tag can replace an existing model of the same name.

- **Basalt** and **llama.cpp** download for the managed engines in Launcher. The [library](../../crates/kiln-core/src/studio/library.rs) filters public Hugging Face repositories by their `basalt` or `gguf` tag and skips gated ones. Only files with a size and SHA-256 in the repository manifest appear, and downloads pin the repository commit. A split GGUF needs every part. Kiln adds the only adapter and the F16 projector of that repository, and leaves draft and calibration files out of the list. Entries live in `~/.config/kiln/studio/library`.

Before a managed download, Kiln looks for the same SHA-256 among its own models, the Hugging Face cache and Ollama blobs. It copies a match with a reflink where the filesystem supports one and verifies the copy. A projector is named after its digest, so repositories that publish the same file share it. If a local file already has the name of a new model, the new one gets a digest prefix. The same applies when another model already uses the model name. The review quotes the speed of a local benchmark only for a model of similar size and placement on the same GPU. It never predicts one. The disk estimate counts copies in full, since a cache on another filesystem cannot share blocks. The review names files with the wrong size that Kiln will replace. It only replaces files it recorded with the same digest and refuses any other file with that name. If a file has the right size but fails its checksum, Kiln stops and asks you to move it aside. A first download that is canceled before any file finishes leaves no entry behind.

### Qwen4 35B

Select **Qwen4 35B** when [adding Strata](../architecture/deployment.md#service-catalog) to start with Compact. For a running Compose service search for `qwen4` and choose a variant offered by the container. The picker goes up to 1,048,576 tokens. Strata must list the selected context for that exact build. Reduce it if the estimated cache leaves too little room for weights. With Ollama the context only changes the estimate.

### Mistral 5

Mistral 5 Nano appears as `nemochonk` in Strata 0.2.35 or later and as `mistral-5-nano` in the Ollama library. Its architecture needs Ollama 0.40.25. Update an older service through [Check images](images.md) first. Strata's Compact variant needs about 40 GiB of combined RAM and VRAM and Ollama's Q4_K_M about 55 GiB. Ollama tags built for MLX have no weights that Kiln can install.

A Strata variant that is already on disk also appears under [Models](models.md#downloaded-strata-models), where one button opens its review.

## Reading the estimate

The context selector is a planning input for Ollama. It sets the deployment context for Strata. The review shows the model ID, estimated working memory, cache, storage and currently available memory. Hardware fit does not guarantee architecture support, working tools, acceptable speed or successful generation.

- Kiln reads available RAM from Linux, the most free memory on one NVIDIA GPU via an optional `nvidia-smi` probe, and free space at the standard Compose model mount inside the container. A question mark means the measurement is unavailable. Loopback-only endpoints have unknown disk space. Kiln probes GPU memory inside the selected Compose container and on the host for loopback endpoints. Container limits, other clients and placement policies can change the outcome.
- The memory estimate uses weight size plus 8% and 0.75 GiB for working buffers, then adds a cache for one session. Registry layer sizes include quantization and may include a projector. Strata provides its own weight placement and cache estimates through its bundled catalog. A Modelfile reuses its installed base.
- When available, Kiln uses architecture dimensions from Ollama's weight metadata page, Hugging Face config.json or the first 2 MiB of a local GGUF header. The FP16 cache calculation multiplies context tokens by layers, KV heads, combined key and value widths and two bytes. If the page or config.json gives no single KV head count, Kiln requests the first 2 MiB of the selected weights from the registry and adds up the heads of each layer. Models such as Mistral 5 use attention in only some layers. If a model such as Gemma 4 combines that list with a sliding window, Kiln keeps the starred estimate because the sum would count the full context in every layer. Fixed-size recurrent state, sliding windows and compressed caches can differ. Without dimensions, the starred estimate uses 128, 256 or 512 KiB per token for weights up to 6 GiB, up to 20 GiB or larger.
- Kiln checks disk space with 0.5 GiB headroom. It compares working memory with free VRAM first, then considers a RAM or split placement leaving 2 GiB of RAM free. Memory and published context warnings are advisory. Kiln blocks installation if a measured storage requirement exceeds free space. For registry pulls the sum of all layers is an upper bound because some layers may already be cached. Shared blobs and temporary files can change actual disk use.

## Progress and recovery

Ollama reports per-layer progress. Import shows hashing and upload progress. Strata reports deployment stages while its container handles downloads and loading. A moving bar shows activity until a stage reports a percentage. Closing the panel keeps the job running in the shell. Cancel interrupts transfers. Once model creation begins, let it finish. During Compose recreation Kiln waits for the command to finish before rolling back a cancellation. Cached or completed layers can remain. Retry rebuilds the preview and asks again.

OpenCode and Pi can use the installed model from Models after refresh. **Add to Open WebUI via LiteLLM** is optional for Compose runtimes. The preview shows the new shared alias. This step adds a dedicated route to the local backend, recreates LiteLLM and checks its model listing. Refresh WebUI after the change. Existing aliases and fallback rules stay in place. If routing fails after the model installed, the model remains available directly.

Kiln saves the previous version of each changed YAML file beside it with the suffix `.kiln-backup`. It attempts to restore that file and recreate the affected service on failure or cancellation. A concurrent edit stops automatic restoration. Inspect backups and service health after an interrupted deployment. These backups contain private configuration and are replaced on the next change.

## CLI

The widget calls the same CLI for preview and installation. This example only browses and estimates.

```bash
kiln catalog engines
kiln catalog search --data '{"runtime":"ollama","source":"ollama","query":"gemma"}'
kiln catalog variants --data '{"runtime":"ollama","source":"ollama","name":"gemma3"}'
kiln catalog preview --data '{"runtime":"ollama","source":"ollama","name":"gemma3","variant":"4b","context":8192}'
```

For installation, pass the same request to `kiln catalog install --data` with the preview's token added as a field. Kiln recomputes the plan and verifies the token before applying it. The token covers observed metadata and the resolved settings of affected Compose services. Installation retains the reviewed GGUF file handle or Modelfile contents. Kiln checks service settings again before recreation and after restoring a backup. Registry tags can still change while Ollama downloads.

## Sources

[Panel](../../AddModel.qml), [selection](../../crates/kiln-core/src/acquire.rs), [catalogs](../../crates/kiln-core/src/catalog.rs), [capacity](../../crates/kiln-core/src/fit.rs), [transfers](../../crates/kiln-core/src/wire.rs), [deployment edits](../../crates/kiln-core/src/reconfigure.rs), [Ollama model creation](https://docs.ollama.com/api/create), [Hugging Face GGUF support](https://huggingface.co/docs/hub/ollama), [Strata's Mistral 5 guide](https://github.com/Niko1221/Strata/blob/main/docs/NEMOCHONK.md)
