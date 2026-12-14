<img src="icon.svg" width="88" alt="">

# Kiln for Omarchy

**Status** · Installable from source on Omarchy 4.6. The release installer needs a published tag.

A bar panel for managing coding models on Omarchy 4.6. Use it to find a model
that fits this computer, watch its download, open Pi, or connect to a model
shared by another machine. It works with the built-in Agents widget disabled.
The panel uses Omarchy's own catalog, model engine and default agent.

## Install

Review the source first. A bar plugin runs inside your desktop shell. Install
directly from Git with Omarchy's own plugin manager.

```bash
omarchy plugin add https://github.com/Arzaroth/Kiln.git --enable
```

Update this installation with `omarchy plugin update arzaroth.local-models`.
If you already have a source checkout, `scripts/install.sh` copies just the
runtime and licence. Run it again to upgrade that copy. Pick one installation
method per machine.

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
shell language, with English and French translations.

## This computer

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
| Tab | Switch between this computer and the tailnet |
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

Removing the widget leaves models, defaults, downloads and shares in place.

## Development

Use Node 22, Ruby 3.4, Python 3, Qt 6 Declarative, jq and ShellCheck.
Keep the virtual environment outside the plugin directory because Omarchy
rejects symlinks in plugins.

```bash
python3 -m venv /tmp/kiln-venv
source /tmp/kiln-venv/bin/activate
pip install --require-hashes -r tests/requirements.txt
gem install --no-document bashcov -v 4.0.3
shellcheck scripts/*.sh tests/*.sh tests/qml/*.sh
tests/qml/run.sh
scripts/coverage.sh --check
```

The 98% floor includes the Qt panel, model logic and distribution scripts.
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
operations to Omarchy. Kiln ships its own UI, command adapter and tests.

[MIT](LICENSE) · [Source](https://git.arzaroth.com/Arzaroth/Kiln) · [GitHub mirror](https://github.com/Arzaroth/Kiln)
