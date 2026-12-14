# Changelog

## [Unreleased]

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
