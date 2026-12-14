# Kiln

Kiln is a Linux CLI for AI runtimes with an optional Omarchy 4.6 bar plugin. Start with [the brain](brain/BRAIN.md). Read the relevant leaf and verify it against the linked sources. Update the leaf in the same branch whenever a contract changes. Use the `brain` skill to maintain links, terms and decisions.

## Invariants

- Treat user deployment files, credentials, Modelfiles and workload data as private. Ship only generic templates. Never log resolved Compose configuration or chat bodies.
- Use Compose service identities for containers and validate model targets before mutation. Keep adoption free of service restarts and downloads. Never delete volumes on an update.
- Keep coding sessions on explicit runtime endpoints. Never turn a routed alias into a local model. Restrict the session bridge to loopback, one model, a temporary token and chat completions.
- For native recipes, Omarchy owns model files, services, shares, SSH pairing and defaults. Use its native commands and never write engine state directly.
- Keep catalog and peer text plain. Validate recipe IDs and host names and pass arguments as arrays. Local management commands never target peers.
- Confirm setup, update, removal, sharing and pairing. Recheck the target and current actions at confirmation time. Keep Cancel first.
- Keep queries on demand. A closed panel does no periodic polling. A detached Omarchy job can outlive the panel.
- Test against simulated commands and temporary homes. Keep real models, settings and network peers untouched.
- The manifest and IPC target share the stable ID `arzaroth.local-models`. Keep English and French keys and placeholders in sync.

## Conventions

Use layered commits with a bracketed branch prefix. Keep each branch within 149 changed files. Put user-visible changes under Unreleased in [the changelog](CHANGELOG.md). Use the project `release` skill to publish from Forgejo through the GitHub mirror.

Run `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo build --locked`, `cargo test --workspace --locked`, `python3 -m unittest discover -s tests`, `shellcheck scripts/*.sh tests/*.sh tests/qml/*.sh`, `node --test tests/*.mjs`, `tests/qml/run.sh`, `scripts/coverage.sh --check` and, on Omarchy, `tests/run.sh`. Keep combined line coverage at or above 98%. Run GUI checks through the dedicated AGENT output on a shared desktop.
