# Local Models for Omarchy

A bar panel for managing coding models on Omarchy 4.6. Use it to find a model
that fits this computer, watch its download, open Pi, or connect to a model
shared by another machine. It works with the built-in Agents widget disabled.
The panel uses Omarchy's own catalog, model engine and default agent.

## Install

Run these commands **from this directory** on an Omarchy 4.6 desktop. The
plugin needs no build step. Copy the files into a new directory so an
existing installation is never overwritten accidentally.

```bash
(
  set -e
  omarchy plugin validate .
  plugins="$HOME/.config/omarchy/plugins"
  target="$plugins/arzaroth.local-models"
  mkdir -p "$plugins"
  mkdir "$target"
  cp -R manifest.json *.qml Models.js i18n LICENSE "$target/"
  omarchy-shell shell rescanPlugins
  omarchy plugin enable arzaroth.local-models --section right
)
```

Click the memory chip on the bar or run
`omarchy-shell arzaroth.local-models toggle`. The interface follows the
shell language, with English and French translations.

## This computer

Select a row to see its recipe ID and available actions. Installed models
come first, followed by compatible coding models. **Recommended** comes
from Omarchy's hardware assessment. Images, music and video are excluded.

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

Run `node --test tests/models.test.mjs` for the portable checks. On an
Omarchy desktop, `tests/run.sh` also validates the manifest and exercises
the panel in a separate Quickshell process without opening a window. The
harness gives it a temporary home and a simulated model CLI. It checks
selection, stale confirmations, command failures and the exact removal
target without contacting a model or a peer.
