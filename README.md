<img src="icon.svg" width="88" alt="">

# Kiln

Manage local AI runtimes from a Linux terminal or the Omarchy bar.
Inspect loaded models, open OpenCode or Pi, manage Ollama weights and
control a Docker Compose deployment without changing your agent defaults.

**Status** · Installable from source. The release installer needs a published tag.

## Install

The core needs Python 3.11 or newer and PyYAML. Docker with Compose v2 is
needed for managed containers. The optional bar widget needs Omarchy 4.6.
Review the source before installation. Run one of these from the checkout.

```bash
scripts/install-core.sh    # CLI only
scripts/install.sh         # CLI and Omarchy widget
```

The installer puts the command in `~/.local/bin`. Run the same script to
upgrade. The CLI works independently of the desktop. To manage the widget
with Git instead, install the CLI separately and use
`omarchy plugin add https://github.com/Arzaroth/Kiln.git --enable`.
Use `omarchy plugin update arzaroth.local-models` for that widget.

Once a [release](https://github.com/Arzaroth/Kiln/releases) is available,
download and review the installer, then run it with `--release` for the
latest version or `--version X.Y.Z` for a specific tag.

```bash
curl -fsSLo install-kiln.sh https://raw.githubusercontent.com/Arzaroth/Kiln/master/scripts/install.sh
less install-kiln.sh
bash install-kiln.sh --release
```

The installer compares the archive to the release's SHA256SUMS before
extracting it. It refuses to overwrite an installation managed by Git.

Click the memory chip on the bar or run
`omarchy-shell arzaroth.local-models toggle`. The interface follows the
shell language, with English and French translations. The header shows the
widget version even when the list is empty. Compare it with `kiln --version`
to check that the CLI and widget match.

To inspect the running widget without opening the panel, run
`omarchy-shell arzaroth.local-models.info refresh` once, then
`omarchy-shell arzaroth.local-models.info status`. Wait for `loading` to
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

- **Models** shows installed Ollama models, the Strata model and configured
  loopback endpoints. OpenCode and Pi use Omarchy's agent window class.
  Load or unload an Ollama or Strata model to manage memory. Remove deletes
  an Ollama tag. Compose selects the Strata model and retains its files.
  Disk sizes can include layers shared by multiple tags.
- **Services** shows service versions, health, start and stop controls, the
  WebUI launcher and any aliases with configured LiteLLM fallbacks.
- **Omarchy** shows the native catalog. **Tailnet** manages native shares.
  Without a deployment or endpoints, the widget shows just the native views.

### Add a model from the bar

Click **+ Add model** or press **+**. Choose a running runtime, then search
Ollama or Hugging Face, pick a variant and review memory and disk estimates
before installing. For example, search for `gemma` and select a size or
quantization tag. Search contacts the selected public catalog. You can also
import a local GGUF or a trusted Modelfile.

The estimate uses the selected weights, context cache and available hardware.
An asterisk marks a rough cache estimate. No extra package is required.
The Strata picker uses its own supported model list. Replacing a Strata model
recreates that service. Adding a shared WebUI route also restarts LiteLLM.
See [Add a model](brain/features/add-model.md) for calculation details, limits,
cancel and retry behavior, deployment recovery and CLI examples.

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
  "local": {"kind": "ollama", "port": 11434}
}
```

Use only trusted endpoints. A local port can itself proxy remote models.
The [runtime guide](brain/features/runtimes.md) covers custom models,
GPU sharing, clients and limitations.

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
  local or paired model. **Open Pi** starts a session on a running model
  without changing that default.
- **Remove** asks before stopping a model and deleting its files. It can
  also cancel a download. If you remove the default, select a replacement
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
Choose **Open Pi** once paired. The host manages the model's lifecycle.
Pairing persists after the widget is removed. To forget an entire host,
use `omarchy models forget HOST`.

## Controls and refresh

| Key | Action |
| --- | --- |
| Up / Down or k / j | Select a model |
| Left / Right or h / l | Select an action |
| Enter or Space | Invoke the selected action |
| Tab / Shift+Tab | Next / previous tab |
| r | Refresh the current view |
| Delete or x | Request removal |
| Esc | Cancel a confirmation or close the panel |

Confirmations start on **Cancel**. Use Left or Right and Enter to confirm.

The panel reads `omarchy models list --json` on open and follows the engine's
`status.json` for progress. It checks status, free memory and live model
memory every eight seconds while open. Tailnet discovery runs when you
open that tab, refresh it or finish a command there. Omarchy owns the
catalog and network caches. The widget keeps no separate model database.

## Disable or uninstall

```bash
omarchy plugin disable arzaroth.local-models
omarchy plugin remove arzaroth.local-models
```

Removing the widget leaves the CLI, configuration, containers, models,
defaults, downloads and shares in place. Keep the private deployment
directory while the original project uses its compatibility links.

## Development

Use Node 22, Ruby 3.4, Python 3.11+, Qt 6 Declarative, jq and ShellCheck.
Keep the virtual environment outside the plugin directory because Omarchy
rejects symlinks in plugins.

```bash
python3 -m venv /tmp/kiln-venv
source /tmp/kiln-venv/bin/activate
pip install --require-hashes -r tests/requirements.txt
pip install coverage==7.18.0 PyYAML==6.0.4
gem install --no-document bashcov -v 4.0.3
shellcheck scripts/*.sh tests/*.sh tests/qml/*.sh
python3 -m unittest discover -s tests
tests/qml/run.sh
scripts/coverage.sh --check
```

The 98% floor includes Python, the Qt panel, model logic and distribution scripts.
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

[MIT](LICENSE) · [Source](https://git.arzaroth.com/Arzaroth/Kiln) · [GitHub mirror](https://github.com/Arzaroth/Kiln)
