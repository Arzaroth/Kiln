# Kiln roadmap

Kiln manages existing model servers and native Omarchy recipes. See the [glossary](brain/glossary.md) and [decisions](brain/decisions/README.md) for boundaries.

## M0 - Foundation

- [x] Independent MIT plugin with its own installation path and IPC target.
- [x] Mocked desktop and distribution checks, native shell tests and a 98% coverage gate.
- [x] GitHub source, Forgejo pull mirror and tag-based packaging.

## M1 - Model management

- [x] Show recommendations, memory, status and download progress.
- [x] Set up, start, stop, update and remove models. Select a default and open Pi.
- [x] Discover tailnet peers and offer sharing and pairing.
- [x] Support keyboard navigation and English and French labels.

## M2 - Independent runtime management

- [x] Adopt an existing Compose project in place and preserve its service identities.
- [x] Add missing services from the widget with device detection, configuration, progress and health checks.
- [x] Support a standalone CLI, optional desktop and private deployment templates.
- [x] List Ollama, Strata and loopback providers. Manage Ollama weights and service lifecycles.
- [x] Show GPU contention, model budgets and routing fallbacks.
- [x] Launch OpenCode, Pi and Open WebUI.
- [x] Browse public and Strata catalogs, estimate capacity, install or import variants and optionally add WebUI routes.

## M3 - First release

- [x] Package the Rust CLI and widget for Linux x86_64 and aarch64 with explicit Selvedge updates.
- [ ] Verify on a dedicated Omarchy desktop with an existing model and a consenting peer.
- [x] Publish [Kiln 1.3.1](https://github.com/Arzaroth/Kiln/releases/tag/v1.3.1) and verify clean CLI and widget installs in disposable profiles.

## Service management

- [x] Add services from the panel and inspect model RAM and VRAM on hover.
- [x] Check image versions, preserve accelerator variants and offer confirmed rollback.

## Later

Consider more translations and expanded hardware diagnostics when supported by Omarchy.

## Not planned

Running an inference server, maintaining a separate model catalog, tracking subscriptions or managing Tailscale credentials. Kiln stores only the source, size and digest of the models you add.
