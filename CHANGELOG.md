# Changelog

## [Unreleased]

### Added

- Launcher shows free RAM next to VRAM, labels each download by where it fits and warns when an engine hits its RAM limit, stalls on memory or is swapped out.
- **Auto** under Performance picks settings from your fastest matching benchmark or your hardware. New installs start with it.
- **Switch engine** replaces the running model in one step. Linked chat apps reconnect with their conversations, and the previous engine comes back if the new one does not load.

- **Add model** searches Hugging Face for Basalt packs and GGUF models for Launcher. It groups split files, adapters and vision projectors, and shows where the model would fit and the closest speed you have measured.
- Kiln reuses matching files from your Hugging Face cache, Ollama or other models instead of downloading them again.
- **Delete model files** in Launcher frees disk space and keeps files that another model uses.

- **API for apps** gives every app one local address and the model `kiln/auto`. Kiln picks a model for each request from its speed here, its context and your past choices, and explains the last choice.
- **API for apps** can also search by meaning, transcribe recordings and read text aloud in 30 languages. These run on the processor only while an app needs them.
- Launcher installs the Ajax tool router for Odysseus. It runs only while you chat and frees its GPU memory afterwards.
- The model `kiln/knowledge` answers from folders you choose and from lines you asked Kiln to remember. Add and remove both under **Documents and memories** in Launcher. The index stays on this computer.

- Launcher shows VRAM per engine, loading progress, an estimated time to the first token from your benchmarks, and why Auto chose an engine.
- Mark favorite models with **F**. Favorites and recent models lead the model list. Performance profiles are one click away.

### Changed

- `kiln gaming off` restarts the managed engine that `kiln gaming on` stopped and reconnects its chat apps. You no longer need to disconnect them first. An engine that had already exited stays stopped.
- Auto now prefers the largest download that leaves enough memory free.

## [1.13.0] - 2027-01-02

### Added

- Run Ajax-9B and local GGUF models with managed llama.cpp in Launcher. Discover standalone files and complete split models, group adapters and vision projectors, and toggle MTP drafting for compatible models.
- Connect Odysseus to one selected model and optionally route tool and thinking decisions to a local Jeff server.

## [1.12.0] - 2026-12-31

### Added

- Pick a model first in Launcher. Auto prefers installed engines and learns from local benchmarks. Pin an engine and variant or browse one engine manually.
- Refresh Launcher to discover local Basalt packs. Add verified downloads and Strata setup choices through `models.json` without updating Kiln.
- Try Q4_0 and streamed KV caches for Qwen4 on RTX40.
- Choose a speculative window for managed Qwen4 on Basalt RTX40 or Ada. Compare runs with the stock engine in Launcher.
- Gaming mode now stops managed Basalt and blocks new managed starts and cache trials until gaming ends. Restart Basalt explicitly afterward.

### Fixed

- Basalt installation no longer requires port 8080 to be free. Startup still checks your selected port.

## [1.11.0] - 2026-12-28

### Added

- Open Launcher with L to choose the engine, model and client in the bar. The footer shows the services that choice needs.
- Install a GPU-specific Basalt release, pick a Qwen pack and compare cache formats using local measurements.
- Launch a standalone console or local shortcut. Connect a dedicated Open WebUI, LibreChat, LobeHub or AnythingLLM instance to a single runtime model.
- Choose Qwen4 35B Compact when deploying Strata. The model picker now accepts contexts up to 1,048,576 tokens, subject to the selected Strata variant's limits.
- Connect standalone Strata, Basalt, Basalt-RTX40, Basalt-Ada and Basalt-Ampere servers on loopback. Models shows the reported context and offers load and unload when the engine reports residency.

### Fixed

- Image updates and rollbacks now show the original and selected versions together in a compact panel. A moving bar shows when the job is running.

## [1.10.1] - 2026-12-26

### Fixed

- The confirmation buttons for replacing a Strata model and deploying a service no longer overflow.
- The model installation page no longer leaves a large empty area, and a moving bar shows activity while Strata loads the model.

## [1.10.0] - 2026-12-26

### Added

- **Models** lists every downloaded Strata model. Press play on one to review and confirm the replacement without searching for it again. It keeps the current context when the model supports it, and the review can change it.
- `kiln catalog installed` lists the downloaded Strata variants and their supported contexts.

## [1.9.0] - 2026-12-25

### Added

- Run Mistral 5 Nano through Strata or Ollama. New deployments use Strata 0.2.41 and Ollama 0.40.25. On an existing deployment, choose **Check images** and update the service before adding the model.

### Fixed

- Replacing the Strata model works again. Strata refused to start a different model under its saved launch, so Kiln restored the previous one.
- The memory estimate for models that publish a cache size for each layer, such as Mistral 5, no longer assumes that every layer has the same one. Kiln also reads the dimensions of Hugging Face GGUF files whose repository has no `config.json`.

## [1.8.2] - 2026-12-18

### Fixed

- `kiln --update` now finishes the rename from `arzaroth.local-models` to `arzaroth.kiln` when Omarchy loads the updated widget. The bar keeps one entry with the same position and settings. Change custom shortcuts to use the new ID.
- The panel shows **Update** only when a newer release is available. Click the version or press **u** to check manually.

## [1.8.1] - 2026-12-18

### Fixed

- Run `kiln --update` from 1.6.0 to update the CLI and Omarchy widget together. The widget keeps its existing ID, bar position and settings. New installations use `arzaroth.kiln`.
- If a previous update left the 1.7.0 or 1.8.0 CLI with the old widget, follow the [one-time repair steps](https://github.com/Arzaroth/Kiln/blob/v1.8.1/README.md#upgrading-from-arzarothlocal-models).

## [1.8.0] - 2026-12-18

### Added

- Check for releases with **Updates** in the panel header. When a release is available, the banner offers **Update Kiln** or shows how to upgrade an externally managed installation.
- Click the trash icon on an Omarchy model or removable Ollama tag to review and confirm removal.

### Upgrading

If your widget still uses `arzaroth.local-models`, follow the [one-time migration steps](https://github.com/Arzaroth/Kiln/blob/v1.8.0/README.md#upgrading-from-arzarothlocal-models) to keep a single bar entry.

## [1.7.0] - 2026-12-16

### Added

- Run a model from its row with the terminal icon or Enter. Kiln loads idle Ollama and Strata models first when they support **Load**.
- Choose OpenCode or Pi in **Settings** with the gear or comma key. The choice applies to managed models, running Omarchy models and paired peers.

### Changed

- The Omarchy plugin and IPC target are now `arzaroth.kiln`. For a script installation, run the [new widget installer](https://github.com/Arzaroth/Kiln/blob/v1.7.0/README.md#install) once to migrate `arzaroth.local-models` in place. Older versions of `kiln --update` may update only the CLI. See the [migration guide](https://github.com/Arzaroth/Kiln/blob/v1.7.0/README.md#upgrading-from-arzarothlocal-models) for Git installations and custom shortcuts.

## [1.6.0] - 2026-12-15

Choose **Services → Check images**, then **Update all** (**a**) to review the available updates together. Upgrading Kiln itself leaves service images and models alone.

### Added

- Review the current and proposed tags for each running service. Kiln excludes skipped versions and stopped services.
- Confirm once and follow each service through download, restart and health checks. If one fails, later services stay untouched and earlier updates remain installed.
- Preview the same plan with `kiln images update-all`. See the [image update guide](https://github.com/Arzaroth/Kiln/blob/v1.6.0/brain/features/images.md) for CLI confirmation and recovery.

### Fixed

- If Docker stops responding during a service replacement, updating other services through Kiln now preserves the interrupted service’s rollback option.

Back up persistent data before restarting services. Restarts can interrupt clients or trigger cloud fallbacks. Each updated service has its own rollback option, which requires the previous local image and cannot undo database migrations.

## [1.5.0] - 2026-12-14

Kiln can now check for Docker image updates from the **Services** tab. Updating Kiln itself leaves running services and models alone. For script installations, click the version button or run `kiln --update`.

### Added

- Choose **Check images** or press **i** to check Docker Hub and GHCR for Ollama, Strata, LiteLLM and Open WebUI. Hover over a service's arrow to see the newest matching tag.
- Browse newer stable tags in the same major version and build variant, skip a release or enable daily checks while the panel is open. Image installation always requires confirmation.
- Follow the pull, recreation and health check for the selected service. Roll back to its previous local image, even if a failed recreation left the container missing.
- Run `kiln images check` to refresh versions from the CLI or `kiln images status` to read cached results. See the [image update guide](https://github.com/Arzaroth/Kiln/blob/v1.5.0/brain/features/images.md) for commands and recovery.

### Before updating a service

Back up persistent data. A restart can interrupt clients or trigger cloud fallbacks. Rollback requires the previous image to remain available locally and cannot reverse database migrations.

## [1.4.0] - 2026-12-14

Run `kiln --update` or click the version in the panel to update a script installation. The service catalog requires Docker with Compose v2 and a local Unix socket. Updating Kiln leaves existing services and models alone.

### Added

- Add Ollama, Strata, LiteLLM and Open WebUI from **+ Add service** or press **s**. Check Docker and GPU access, configure the bundled stack, review dependencies and follow image pulls, startup and health checks.
- Hover over Kiln to see RAM and VRAM used by loaded local models. Missing measurements are marked separately from zero usage.

### Changed

- Use the play or eject button on each supported model row to load or unload it. The arrow keys and Enter still work.
- Keep optional Strata memory probes within the inventory timeout. Combine missing readings across aliases without counting the same model twice.

## [1.3.1] - 2026-12-14

First public release. Download the archive for your Linux architecture and verify it against SHA256SUMS. For a CLI-only install run `scripts/install-core.sh` from the extracted directory. For the CLI and Omarchy widget run `scripts/install.sh`. Users of the 1.3.0 development build can run `kiln --update`.

### Added

- Ship the CLI as a standalone Rust binary for Linux x86_64 and aarch64. The host no longer needs Python or PyYAML.
- Check for updates from the version button, **u** or `kiln --check-update`. Use Selvedge to update the CLI and installed widget with `kiln --update`.
- Upgrade recognized Python installations in place and restore the previous command and widget if activation fails.
- Show GPU capacity limits and unsupported runtimes when no coding models fit.
- Adopt and initialize private Docker Compose deployments with the standalone Kiln CLI.
- Browse installed models, load or unload Ollama tags and manage service health from the bar.
- Launch OpenCode and Pi with temporary providers and open the configured Open WebUI.
- Show memory estimates, contention warnings and LiteLLM fallback aliases.
- Display the widget version in the panel header and the CLI version with `kiln --version`.
- Check the running widget's inventory counts over IPC without opening the panel.
- Load and unload the configured Strata model from the bar or CLI without restarting its service.
- Search Ollama and Hugging Face and review context, memory and storage estimates before installing.
- Import local GGUF files and Modelfiles, track transfer progress, cancel and retry.
- Replace a Strata variant or add a shared WebUI route with confirmation and configuration recovery.

### Fixed

- Open coding sessions with the Omarchy agent window class so desktop placement rules apply.
- Refresh cached widget code after a script upgrade so newly supported models and services appear.
- Ship a `qmldir`, so the shell no longer warns that the plugin folder is outside its config folder.
- Reject stale import selections and changed deployment settings before replacing a service.
- Finish an in-flight Compose recreation before rollback and report truncated downloads or stalled transfers.
- Check GPU availability inside the target container and account for potentially cached registry layers.
- Keep provider credentials out of launched clients and keep the model list available when update checks fail.
- Prevent concurrent installations and verify ownership before replacing the CLI.

### Validation limits

Live model downloads, generation, GPU switching and peer pairing still need verification on a disposable deployment.
