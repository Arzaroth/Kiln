# Changelog

## [Unreleased]

- Show GPU capacity limits and unsupported runtimes when no coding models fit.
- Adopt and initialize private Docker Compose deployments with the standalone Kiln CLI.
- Browse installed models, load or unload Ollama tags and manage service health from the bar.
- Launch OpenCode and Pi with temporary providers and open the configured Open WebUI.
- Show memory estimates, contention warnings and LiteLLM fallback aliases.

### Fixed

- Ship a `qmldir`, so the shell no longer warns that the plugin folder is outside its config folder.
