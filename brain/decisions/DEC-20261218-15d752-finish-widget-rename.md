# DEC-20261218-15d752 Finish the Kiln rename when Omarchy loads the updated widget

**Kind** ADR

**Status** active

**Supersedes** DEC-20261218-8763e1

**Who** The user requested that one self-update finish the rename to arzaroth.kiln and keep a single bar entry. Codex chose to complete it on the first load of the updated legacy widget.

**When** 2026-12-18

**What** Package the canonical widget and a local copy of the installer inside the compatibility payload. On load, the legacy widget starts the migration independently of its QML lifetime. Only migrate a script-owned, active legacy entry. Reuse the installer lock, validation, bar settings and rollback checks. Never replace the CLI during this step.

**Why** Released updaters can only replace the plugin at the old path. Keeping that ID indefinitely left shortcuts and the registry inconsistent with new installations.

**Where** `Engine.qml`, `scripts/package.sh`, `scripts/install.sh`, `scripts/stage-widget.sh`, `crates/kiln/src/project.rs`

**Tests** `tests/distribution.sh`, `tests/qml/drive.qml`, `tests/qml/stubs/Quickshell/Quickshell.qml`, `crates/kiln/src/project/tests.rs`, `tests/test_binary.py`

**Evidence** The [1.6.0 updater](https://github.com/Arzaroth/Kiln/blob/v1.6.0/crates/kiln/src/project.rs) targets the old path. The [1.8.1 implementation](https://github.com/Arzaroth/Kiln/pull/7) updated that path but kept the old identity. See [distribution](../architecture/distribution.md#updates).

**Revisit** When updaters that request the legacy path are no longer supported.

**Alternatives** Shipping only the canonical path leaves older widgets stale. Downloading the archive a second time would require network access during widget activation.

**Consequences** The archive is larger. A disabled widget waits for activation. A failed transfer restores the previous widget when possible and records the attempt to prevent a rescan loop. Custom shortcuts must target arzaroth.kiln.
