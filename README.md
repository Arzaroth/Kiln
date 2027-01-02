<img src="icon.svg" width="88" alt="">

# Kiln

Manage local AI runtimes from a Linux terminal or the Omarchy bar.
Inspect loaded models, open OpenCode or Pi, manage Ollama weights and
control a Docker Compose deployment without changing your agent defaults.

[Download Kiln 1.13.0 for Linux x86_64 or aarch64](https://github.com/Arzaroth/Kiln/releases/tag/v1.13.0)

## Install

Kiln runs as a single Linux executable. Building from source needs Rust
1.89 or later, Cargo, a C toolchain and CMake. The installer uses Bash, jq and
flock. Managed containers need Docker with Compose v2. The optional bar
widget needs Omarchy 4.6. The CLI has no host Python or PyYAML dependency.
Small helpers run inside the existing LiteLLM and Strata containers.
Review the source before installation. Run one of these from the checkout.

```bash
scripts/install-core.sh    # CLI only
scripts/install.sh         # CLI and Omarchy widget
```

The installer puts the command in `~/.local/bin`. Run the same script to
upgrade. The CLI works independently of the desktop. To manage the widget
with Git instead, install the CLI separately and use
`omarchy plugin add https://github.com/Arzaroth/Kiln.git --enable`.
Use `omarchy plugin update arzaroth.kiln` for that widget.

For a prebuilt [release](https://github.com/Arzaroth/Kiln/releases),
review the installer and run it with `--release` for the
latest version or `--version X.Y.Z` for a specific tag.

```bash
curl -fsSLo install-kiln.sh https://raw.githubusercontent.com/Arzaroth/Kiln/master/scripts/install.sh
less install-kiln.sh
bash install-kiln.sh --release
```

The installer compares the archive to the release's SHA256SUMS before
extracting it. It refuses to overwrite an installation managed by Git.

### Upgrading from arzaroth.local-models

Run `kiln --update` from a script installation of 1.6.0 or 1.8.1.
When Omarchy loads the updated widget, Kiln changes the plugin and bar
entry to `arzaroth.kiln` in place. The widget keeps its position and
options. A disabled widget waits until you enable it. Change custom
shortcuts to use `arzaroth.kiln`.

If a previous update left a 1.7.0 or 1.8.0 CLI paired with the old
widget, those CLIs refuse the old path before contacting GitHub. Run
`scripts/install.sh --release` once from a current checkout to repair
that combination or recover from a failed migration.

For a Git installation, rename the checkout directory under
`~/.config/omarchy/plugins` from `arzaroth.local-models` to `arzaroth.kiln`
and run `omarchy plugin update arzaroth.kiln`. If the old widget was on
the bar, run `omarchy bar set arzaroth.local-models id arzaroth.kiln`
to keep its position. Update any custom shortcuts that use the old ID.

### Using the widget

Hover over the memory chip to sample RAM and VRAM held by local models.
The tooltip uses live readings and marks incomplete totals. See
[model memory](brain/features/runtimes.md#model-memory) for details.

Click the memory chip on the bar or run
`omarchy-shell arzaroth.kiln toggle`. The interface follows the
shell language, with English and French translations. The header shows the
widget version even when the list is empty. Compare it with `kiln --version`
to check that the CLI and widget match.

Click the version or press **u** to check for a release.
When a newer version is available, a banner shows its version and an
**Update** button. Click it to recheck the release and confirm the
update. For an externally managed installation, the banner shows how to
upgrade. Ordinary inventory refreshes only read the cached result.

```bash
kiln --check-update
kiln --update
```

Selvedge updates the CLI and any script-installed widget together. A CLI-only
installation stays CLI-only. Use the original installer for Git or package
manager installations. For container versions use **Services** or
`kiln images check`. The separate `kiln update SERVICE --apply` command
pulls the tag already configured in Compose. See [distribution](brain/architecture/distribution.md)
for archive layout, ownership checks and recovery.

To inspect the running widget without opening the panel, run
`omarchy-shell arzaroth.kiln.info refresh` once, then
`omarchy-shell arzaroth.kiln.info status`. Wait for `loading` to
be false before reading the model, service and native recipe counts.
If a Git-managed widget still shows an old version after an update,
restart the Omarchy shell when convenient. The script installer gives
changed widget files fresh paths so the running shell can load them.

## Start here

```bash
kiln list
kiln list --json
kiln routes
kiln opencode strata/qwen3.8-flash-next-iq2_xs
kiln pi ollama/example:latest
kiln webui
```

Use a runtime/model ID printed by `kiln list`. Launching a client can
load weights on the first request. The list reads metadata only.
OpenCode and Pi use a temporary provider scoped to the selected model.
Open WebUI uses your deployment's configured routes, including any external
providers and fallbacks. Check `kiln routes` before sending private data.

### Run a model from the bar

Click the terminal icon on a model row or select the row and press **Enter**.
Hover over the icon to see which app will open. Use the gear or press **,**
to open **Settings**. Click **OpenCode** or **Pi**, or use the arrow keys
and press **Enter**. Kiln remembers the choice across sessions. OpenCode
is the default. Without the Kiln CLI, native models open in Pi.

When an idle model offers **Load**, Run waits for it to load successfully.
Closing the panel during loading cancels the launch. The load itself can
still finish. Models without a load control can load on the first request.

- **Models** shows installed Ollama models, the Strata model and configured
  loopback endpoints. OpenCode and Pi use Omarchy's agent window class.
  Use the play or eject icon at the right of an Ollama, Basalt or Strata row to
  load or unload that model. Use the trash icon to remove an Ollama tag.
  Hover for the action name. With the keyboard, select the row, use Left
  or Right to highlight the icon and press Enter. Compose selects the
  Strata model and retains its files. Other Strata models already on disk
  appear as **Downloaded**. Press play on one to replace the current model
  after a confirmation.
  Disk sizes can include layers shared by multiple tags.
- **Services** shows service versions, health, start and stop controls, the
  WebUI launcher and any aliases with configured LiteLLM fallbacks.
- **Omarchy** shows the native catalog. **Tailnet** manages native shares.
  Without a deployment or endpoints, the widget shows just the native views.

### Choose an engine, model and client

Open **Launcher** or press **L** in the bar. Pick a **Model**, check the
selected engine and variant, then choose a frontend. Use the arrow keys and Enter, or click a
row. Escape goes back. The footer shows what this selection needs.
Private Compose engines use LiteLLM for network access. Standalone servers
can run without it. Native recipes and Tailnet remain in their own tabs.

**Auto** groups the models your engines report, downloaded Strata variants
and compatible Basalt packs and GGUF models. No per-model rule is required. Installed choices
come first. When you use **Run benchmark**, the latest median decode speed
for that engine and variant on this GPU helps choose the next time you
pick the model. With no measurements, Auto favors a loaded model. Speeds
depend on the settings and quantization and say nothing about answer quality.

For a specific variant, pick the engine under **Engine**, then pick its
**Model**. Open **Engine** again and select **Pin this engine and variant**
to keep that choice for the family. **Remove pin** restores automatic
ranking. **Auto** returns from manual browsing and honors saved pins.
An unknown name remains selectable separately. You can always browse
one engine directly. Choosing a row never downloads files, runs a
benchmark or stops a service. Review a proposed change before applying it.

- **OpenCode** and **Pi** apply to this launch only. Use the gear to
  change your default. **Engine console** opens a standalone Basalt or
  Strata API port in your browser if that server provides a page there.
  **Custom** saves a shortcut to a local HTTP port. Configure its provider
  directly in that app.
- **Open WebUI**, **LibreChat**, **LobeHub**, **Odysseus** and **AnythingLLM** each get
  a dedicated local Compose project and a private link to the model.
  Review the port and required services, confirm setup, then choose
  **Open** and complete any account setup. These projects are separate
  from the shared Open WebUI in Services. External features and plugins
  have their own network settings. See [dedicated chat apps](brain/architecture/deployment.md#dedicated-chat-apps).
- **Disconnect** stops a dedicated app and its link while keeping data
  volumes. Disconnect before switching its model. If startup fails or a
  session ends, disconnect and set up again.

### Run Ajax with llama.cpp and Odysseus

On Linux x86-64 with an NVIDIA GPU, pick **Ajax-9B** in Launcher. Review
**Install engine and model** to fetch about 7.3 GiB. Kiln verifies the
llama.cpp and CUDA 12.8 archives plus the [Ajax Q4_K_M base, LoRA adapter
and image projector](https://huggingface.co/pewdsiepie/Ajax-9B-GGUF).
**Performance** starts at 32k context with a three-token MTP window.
Choose **Off** to compare without drafting. Stop any other managed engine
before starting. The server binds to loopback and uses a private API key.

Once the model is running, choose **Odysseus** in **Frontend**. Confirm
the port, then open the app and create the first administrator account
right away. The default address is `http://127.0.0.1:17011`. Use local
model discovery in Odysseus. The linked model keeps its real name so
Odysseus recognizes Ajax. The app has its own data and ChromaDB volumes.
It receives neither your home directory nor the Docker socket. External
search services are separate.

Drop standalone GGUF files into `~/.config/kiln/studio/gguf/` and refresh.
For split weights, keep every numbered shard in that folder. Launcher
shows one entry under the first shard’s name once the set is complete.
Use that first file (for example `Example-00001-of-00002.gguf`) as `base`
when adding a model definition.

For adapters or projectors, put the files in the same folder and
merge a definition into `~/.config/kiln/models.json`. Use simple filenames.
Only `base` is required. Set `mtp` from 1 to 8 only for a compatible model.

```json
{
  "llama.cpp": {
    "Example-9B": {
      "base": "example.gguf",
      "adapter": "example-lora.gguf",
      "projector": "mmproj-example.gguf",
      "mtp": 3
    }
  }
}
```

Ajax works best with its [tool router](https://huggingface.co/pewdsiepie/Ajax-Router),
a small model that decides which tools to use and when to think. With an
Ajax model and **Odysseus** selected, choose **Tool router for Ajax** in
Launcher, then connect or reconnect Odysseus. It needs an NVIDIA GPU, git,
uv 0.12.19 or later and about 7 GiB of disk. It uses 2.6 GB of GPU memory
while you chat and stops after ten minutes, or at once in gaming mode.

To use a router you run yourself, start its Jeff server on loopback with
the tool and thinking adapters loaded. Merge the following optional section
into the same file before connecting. It takes priority over the one above.
The key is the exact runtime and model shown by `kiln list`. It can name
another runtime too. Kiln checks both adapters on connection. Disconnect
and reconnect to apply changes. Omit the entry to use Odysseus without
this link. Kiln leaves that router process under your control. Leave out
`port` to use the router Kiln installed with a model whose name does not
start with Ajax.

```json
{
  "routers": {
    "kiln-llama/Ajax-9B": {
      "port": 8765,
      "model": "ajax-router",
      "think": "ajax-think-router"
    }
  }
}
```

### Set up and measure Basalt

On Linux x86-64 with a supported NVIDIA GPU, open **Engine** and select
a suggested build. Kiln checks GPU 0. RTX 40 users can compare RTX40
and Ada. Upstream and Ampere builds appear on compatible GPUs.
Install the NVIDIA driver, CUDA 13 with cuBLAS, uv, curl, tar and
coreutils. Managed services use user systemd. The optional chat apps
also need a local Docker daemon and Compose v2.

Choose **Model** and select a pack. Defaults include Qwen4 35B A3B
NVFP4 and MXFP8, and Qwen3.8 Flash Next IQ2_XS. Review the size before
installing. The pinned archives and packs are verified before use.
Use **Verify installed pack** with Basalt stopped to check a local copy.
Review the replacement download if the checksum has changed.
Allow extra space for Python dependencies and temporary files.
**Performance** offers automatic, speed, balance, quality and long-context
settings. **Auto** reuses your fastest benchmark at the chosen context. With
no matching run it picks a cache format and reserves from your hardware.
Select a setting repeatedly to change it. Context is an allocation
limit. A large value can exhaust memory before your first prompt.

Start Basalt and wait for the selected model to load. Reopen coding
sessions after each restart. Choose a frontend on the running engine. Kiln keeps its files in ~/.config/kiln/studio.
The console can request the token in the key file there. Keep it private.
You can also [register your own server](#connect-runtimes).

**Run benchmark** measures three short synthetic generations.
Failed or incomplete streams are discarded.
**Compare runs** shows median decode speed, first-token delay and actual
token counts. With managed Basalt stopped, **Find fastest KV cache** tries
three formats and saves the fastest measured setting. Throughput depends
on prompt length, buffering and memory pressure. These tests do not
measure long-context performance or answer quality. See the
[measurement protocol](brain/features/runtimes.md#managed-basalt).

### Switch engines

With an engine running, choose another installed model and select
**Switch engine**. The review names both engines and the apps that will
reconnect. Chat apps keep their conversations, address and account.
If other models are loaded, choose **Unload other models first** to free
their memory. If the new model does not load, Kiln starts the previous
engine again and reloads what it unloaded.

Open requests end during a switch. Reopen OpenCode and Pi sessions after it.

### Find your way in Launcher

Press **F** on a model to add it to your favorites. Favorites and the last
models you used come first in the list. Performance profiles sit under the
actions while the engine is stopped. **Engine** explains why Auto chose the
current one. Reviews estimate the time to the first token once you have run
a benchmark for that model.

### Check memory before you launch

Launcher shows free VRAM and RAM, and how much RAM each local engine uses.
Every download says where it fits:

| Label | Meaning |
|---|---|
| Fits in VRAM | The whole file fits on the GPU |
| VRAM + RAM | Fits in VRAM and half of your RAM |
| Tight fit | Needs most of your RAM |
| Reads from disk | Larger than your memory, so expect slow replies |

A warning appears if an engine reaches its container RAM limit, keeps
waiting for memory or has been moved to swap. Kiln reads these figures
when you open or refresh Launcher. `kiln studio status` prints them.

### Change models without a Kiln release

Use **+ Add model** to find new Basalt packs and GGUF models on Hugging
Face. See [Add a model from the bar](#add-a-model-from-the-bar). The steps
below cover files you already have or publish elsewhere.

Running engines report their models on refresh. For a managed Basalt
engine, put a trusted, complete `.basalt` file in `~/.config/kiln/studio/`
or symlink it there. Press **R** in Launcher, choose the suggested
engine and open **Model**. Kiln lists local files without downloading
them. A file with a catalog name keeps its catalog verification rules.
Use a distinct name for your own build. Kiln cannot verify the contents
or engine compatibility of a local file without a catalog entry.

To add a download or a Strata first-run choice, create
`~/.config/kiln/models.json`. Both sections are optional. This example
shows a Basalt pack and a Strata variant. Use the actual model ID,
repository, byte count and SHA-256 from the publisher.

```json
{
  "basalt": {
    "Qwen4-35B-A3B-STQ-2.500bpw-8GB": {
      "repo": "florian862-art/Qwen4-35B-A3B-STQ-Basalt",
      "size": 26497926593,
      "sha256": "2b43b76944a5e5f2f2403db5a8868b5981d1a39c7733f8aa27f47525dae49d87"
    }
  },
  "strata": {
    "nemochonk-compact": {"family": "nemochonk", "variant": "Compact"}
  }
}
```

Kiln fetches `<name>.basalt` from the root of the Hugging Face
repository on `main` only after confirmation. Use letters and digits,
dots, underscores or hyphens in names, starting with a letter or digit.
Avoid duplicate names and `..`. The launcher rereads the file on
refresh. In **+ Add service**, use the arrows to choose a Strata model
supported by your image. For an existing Strata service, use
**+ Add model** to search its live catalog instead.

### Tune Qwen4 on RTX 40

In **Launcher → Engine**, choose Basalt RTX40 or Basalt Ada and a
Qwen4 pack. Under **Performance**, cycle **Speculative window**.
**Auto** keeps Basalt's default. **Off** disables drafting. Choose 2, 4
or 8 to request a verification window. Basalt decides which drafts to
accept. Prompt lookup can add two positions, so a request for 4 can
produce a six-token verification window. A larger window can use more memory or reduce throughput.

On RTX40, Qwen4 also offers Q4_0 and, above 32k context, streamed INT8
and Q4_0 caches. Select **KV cache** to cycle formats. Streaming passes
`--kv-resident 32768` and uses host RAM. For long inputs try Q4_0
streaming, window 8 and 1024 MiB of VRAM reserve. The context setting
alone does not guarantee that a full prompt fits.

Kiln uses the stock Basalt executable. For a comparison, benchmark
**Off** first, then change only the window. Stop the engine between runs.

Before playing, disconnect dedicated engine clients and use
`kiln gaming on`. This stops managed Basalt or llama.cpp and pauses Compose
Ollama and Strata services. `kiln gaming off` restores the same Compose
containers and restarts the managed engine with its last settings. If its
model files changed, start it again in Launcher. External servers
remain under your control. Kiln leaves graphics drivers and clocks alone.

### Add a model from the bar

Click **+ Add model** or press **+**. Choose a running runtime, then search
Ollama or Hugging Face, pick a variant and review memory and disk estimates
before installing. For example, search for `gemma` and select a size or
quantization tag. Search contacts the selected public catalog. You can also
import a local GGUF or a trusted Modelfile.

Choose **Basalt** or **llama.cpp** to download for Launcher. Kiln searches
public Hugging Face repositories and groups split files with their adapter
and vision projector. The review shows the download size, where the model
fits and the closest speed you have measured here. Kiln copies matching
files from your Hugging Face cache, Ollama or another model instead of
downloading them again. In Launcher, **Delete model files** removes a model
and keeps files that another model uses.

The estimate uses the selected weights, context cache and available hardware.
An asterisk marks a rough cache estimate. No extra package is required.
The Strata picker uses its own supported model list. Replacing a Strata model
recreates that service. Adding a shared WebUI route also restarts LiteLLM.
For a new Strata service, select **Qwen4 35B** in **+ Add service** to
start with Compact. For a running service, search for `qwen4` in
**+ Add model** to see available variants and review a replacement.
See [Add a model](brain/features/add-model.md) for calculation details, limits,
cancel and retry behavior, deployment recovery and CLI examples.

### Update service images

In **Services**, choose **Check images** (**i**) and hover over the arrow
beside a service to see its newest stable version. Open the row icon to pick
a tag, skip a release or review an update. **Daily checks** (**d**) is
optional and runs only while the widget panel is open.

Choose **Update all** (**a**) to review the newest compatible image for
each running service. The count excludes skipped versions. Kiln updates
one service at a time and stops on the first failure.

Updating recreates the selected service and checks its health. Back up
persistent data first. **Roll back** uses the previous local image and
cannot undo database migrations. See [image updates](brain/features/images.md)
for compatibility rules, CLI commands and recovery.

### Set up services on a new machine

Install Docker with Compose v2 and make sure your user can run Docker.
Open the bar widget and choose **+ Add service** or press **s**. You can
start with an empty machine. Select **Ollama**, choose CPU or NVIDIA CDI,
then review **Deploy service**. Kiln creates its private configuration on
confirmation and starts LiteLLM first if needed. After startup, use
**+ Add model** to get weights.

The catalog also offers Strata, LiteLLM and Open WebUI. It shows available
RAM and VRAM and checks Docker's NVIDIA device access. Existing containers
stay in place. Use **Services** to start a stopped container. See the
[service catalog](brain/architecture/deployment.md#service-catalog) for
configuration options, progress and recovery.

For terminal setup, inspect the catalog with `kiln services list` or
initialize the [bundled template](crates/kiln-core/templates/compose.yaml)
directly.

```bash
kiln init
```

Review `~/.config/kiln/stack/compose.yaml` before starting anything.
The default Ollama service uses the CPU. Enable GPU access there if needed.
For Ollama and its private network connection, deploy both services,
waiting for each to be ready before continuing.

```bash
kiln deploy ollama --apply
kiln deploy litellm --apply
kiln list
```

These commands can pull images. Open WebUI and Strata are optional.
See the [deployment guide](brain/architecture/deployment.md#fresh-project)
before adding either service.

### Connect runtimes

Read the [deployment guide](brain/architecture/deployment.md) before
choosing a setup. `kiln adopt DIRECTORY` moves the configuration of an
existing compatible Compose project to `~/.config/kiln/stack` and leaves
compatibility links. `kiln init` writes a new private configuration.
Neither command starts a service. You can also use loopback endpoints
without Compose by creating `~/.config/kiln/endpoints.json`.

```json
{
  "studio": {"kind": "lmstudio", "port": 1234},
  "cpp": {"kind": "llama.cpp", "port": 8081, "context": 8192},
  "local": {"kind": "ollama", "port": 11434},
  "ada": {"kind": "basalt-rtx40", "port": 8090, "key_env": "BASALT_API_KEY"},
  "standalone": {"kind": "strata", "port": 8091, "key_env": "STRATA_API_KEY"}
}
```

Keep only entries for servers you run. Use the API port and a unique
runtime name. Kiln reserves `strata` for Compose. For Basalt use
`basalt`, `basalt-rtx40`, `basalt-ada` or `basalt-ampere` as the kind. Start the server
and configure its packs separately. Use `kiln list` for the exact ID,
then run, for example, `kiln opencode ada/qwen4` if the server advertises
`qwen4`. Use only trusted endpoints. A local port can itself proxy remote models.
The [runtime guide](brain/features/runtimes.md) covers custom models,
GPU sharing, clients and limitations.

### Use one address for every app

In Launcher, open **API for apps** and choose **Turn on**. Copy the address
and key into any app that accepts an OpenAI-compatible server and use the
model `kiln/auto`. Kiln picks one of your local models for each request from
its speed here, its context and your past choices. To pick yourself, use an
ID from `kiln list`.

```sh
curl "http://127.0.0.1:18100/v1/chat/completions" \
  -H "Authorization: Bearer $(kiln gateway key)" \
  -d '{"model":"kiln/auto","messages":[{"role":"user","content":"Hello"}]}'
kiln gateway prefer --data '{"task":"code","model":"ollama/my-coder"}'
```

Tasks are `chat`, `code`, `tools`, `long` and `vision`. The service answers
only on this computer and stores no messages. See the
[gateway guide](brain/features/gateway.md) for how it learns and its limits.

The same page adds three abilities for apps. Each is a separate download,
runs on the processor and leaves your GPU free.

| Ability | Endpoint |
| --- | --- |
| Semantic search | `/v1/embeddings` |
| Speech to text | `/v1/audio/transcriptions` |
| Text to speech, 30 languages | `/v1/audio/speech` |

```sh
curl "http://127.0.0.1:18100/v1/audio/speech" \
  -H "Authorization: Bearer $(kiln gateway key)" \
  -d '{"input":"Your model is ready."}' -o ready.mp3
```

They need tar and bzip2. Install FFmpeg for MP3 output and for recordings
from phones and browsers. The voices have an OpenRAIL-M license. See
[local abilities](brain/features/abilities.md) for formats and limits.

### Ask about your documents

Turn on **Semantic search**, then open **Documents and memories** on the
same page. Type a folder path to add its text, Markdown, HTML and PDF files,
or a line for your models to remember. In your app, choose the model
`kiln/knowledge`. Kiln picks a local model as usual and gives it the passages
that match your question, with their file names, and your memories. Requests
to any other model stay as your app wrote them.

```sh
kiln knowledge search --data - <<< '{"text":"When does the lease end?"}'
```

Kiln keeps its copy of the passages in `~/.config/kiln/knowledge` and deletes
it when you remove the folder. PDF files need `pdftotext` from Poppler. See
[documents and memories](brain/features/knowledge.md) for limits.

## Omarchy catalog

Select a row to see its recipe ID and available actions. Installed models
come first, followed by compatible coding models. **Recommended** comes
from Omarchy's hardware assessment. Images, music and video are excluded.

If no model is installed and none of the coding recipes fit, Kiln shows
the unavailable recipes for inspection. Select one to see the reason.
The GPU limit compares the model requirement with total GPU capacity.
Closing applications can free memory but cannot raise that limit. The
**Tailnet** tab can still open a model running on another computer.

- **Set up** asks before downloading the model and starting it. Check the
  download estimate and any third-party runtime publisher below the list.
  Omarchy may prompt to install dependencies. Once Omarchy accepts the
  request, setup continues even if you close the panel.
- **Start** and **Stop** affect only the selected model. The panel shows
  available RAM and, on supported cards, VRAM. A row shows the catalog
  estimate until Omarchy reports a live measurement marked **in use**.
  Setup checks free host RAM. Start respects the engine's current fit
  decision. If memory is short, stop another model and refresh.
- **Update** appears when the catalog has a change for that model. A
  running model restarts during the update. The progress bar shows the
  fraction downloaded when Omarchy reports a total byte count.
- **Set default** changes the system-wide default coding agent to this
  local or paired model. **Run** starts a session on a running model
  without changing that default.
- Click the trash icon on an installed model or press **Delete** to request
  **Remove**. Confirming stops the model and deletes its downloaded files.
  It can also cancel a download. If you remove the default, select a replacement
  to avoid falling back to the last model Omarchy started.

## Tailnet

Opening **Tailnet** asks Omarchy to discover shared models. Select a
running model on this computer and choose **Share** to make it available
on your tailnet. This needs Tailscale, MagicDNS and HTTPS certificates.
Omarchy can open a terminal to set up SSH. **Stop sharing** withdraws
the model even when it is stopped.

On the other machine, select the advertised model and choose **Pair**.
Check the full host and recipe before confirming. Omarchy uses SSH and
accepts a new host key automatically in this mode. If authentication needs
an interactive prompt, use `omarchy models pair HOST RECIPE` in a terminal.
Click the terminal icon once paired. The host manages the model's lifecycle.
Pairing persists after the widget is removed. To forget an entire host,
use `omarchy models forget HOST`.

## Controls and refresh

| Key | Action |
| --- | --- |
| Up / Down or k / j | Select a model |
| Left / Right or h / l | Select an action |
| Enter or Space | Invoke the selected action |
| Tab / Shift+Tab | Next / previous tab |
| , | Open Settings or return to the list |
| r | Refresh the current view |
| u | Check for a Kiln release |
| Delete or x | Request removal |
| Esc | Cancel a confirmation or close the panel |

Confirmations start on **Cancel**. Use Left or Right and Enter to confirm.

The panel reads `omarchy models list --json` on open and follows the engine's
`status.json` for progress. It checks status, free memory and live model
memory every eight seconds while open. Tailnet discovery runs when you
open that tab, refresh it or finish a command there. Omarchy owns the
catalog and network caches. The widget keeps no separate model database.

## Disable or uninstall

If you use **API for apps**, turn it off in Launcher first. For a script
installation, run `scripts/install.sh --uninstall`. It disables
the widget and prints the path to its backup. To disable the widget alone
or remove a Git installation, use Omarchy.

```bash
omarchy plugin disable arzaroth.kiln
omarchy plugin remove arzaroth.kiln
```

Removing the widget leaves the CLI, configuration, containers, models,
defaults, downloads and shares in place. Keep the private deployment
directory while the original project uses its compatibility links.

## Development

The [Rust workspace](Cargo.toml) separates the [CLI](crates/kiln/src/main.rs)
from [runtime and deployment operations](crates/kiln-core/src/lib.rs).
For tests, add Node 22, Ruby 3.4, Python 3.11+, Qt 6 Declarative and ShellCheck.
Keep the virtual environment outside the plugin directory because Omarchy
rejects symlinks in plugins.

```bash
python3 -m venv /tmp/kiln-venv
source /tmp/kiln-venv/bin/activate
pip install --require-hashes -r tests/requirements.txt
gem install --no-document bashcov -v 4.0.3
rustup component add llvm-tools-preview rustfmt clippy
cargo install cargo-llvm-cov --version 0.9.1 --locked
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked
cargo test --locked --workspace
shellcheck scripts/*.sh tests/*.sh tests/qml/*.sh
python3 -m unittest discover -s tests
tests/qml/run.sh
scripts/coverage.sh --check
```

The 98% floor covers Rust, the container helpers, QML, JavaScript and distribution scripts.
See [testing](brain/architecture/testing.md) for individual suites and reports.


Run `node --test tests/models.test.mjs` for the portable checks. On an
Omarchy desktop, `tests/run.sh` also validates the manifest and exercises
the panel in a separate Quickshell process without opening a window. The
harness gives it a temporary home and a simulated model CLI. It checks
selection, stale confirmations, command failures and the exact removal
target without contacting a model or a peer.

## Origins and licence

Kiln is an independent implementation for the Omarchy shell. Development
involved reading Omarchy's Agents widget, Local Models service and native
commands. The widget uses the shell's shared controls and delegates model
operations for native recipes to Omarchy. Kiln ships its own UI, command adapter and tests.

[MIT](LICENSE) · [Source](https://github.com/Arzaroth/Kiln) · [Forgejo mirror](https://git.arzaroth.com/Arzaroth/Kiln)
