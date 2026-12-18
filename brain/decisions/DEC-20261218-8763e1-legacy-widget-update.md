# DEC-20261218-8763e1 Keep the installed widget ID during self-update

**Kind** ADR

**Status** superseded

**Who** The user requested a single update command without duplicate widgets. Codex chose to package both IDs and preserve the installed one.

**When** 2026-12-18

**What** Package the same UI for both Omarchy IDs. Update only the existing script-managed widget. Leave CLI-only installs alone and refuse a conflicting pair, Git checkout, symlink or missing ownership marker. If Kiln cannot check ownership, report the available version and block installation.

**Why** The 1.6.0 updater looks up a fixed archive path and writes to the matching plugin directory. Shipping only the new ID left the widget on the previous version after replacing the CLI.

**Where** `scripts/package.sh`, `scripts/stage-widget.sh`, `crates/kiln/src/project.rs`

**Tests** `crates/kiln/src/project/tests.rs`, `tests/distribution.sh`, `tests/test_binary.py`

**Evidence** The [1.6.0 updater](https://github.com/Arzaroth/Kiln/blob/v1.6.0/crates/kiln/src/project.rs) reported a widget mismatch against the 1.8.0 archive in a disposable install. See [distribution](../architecture/distribution.md#updates).

**Revisit** Before retiring support for clients that request the legacy path.

**Alternatives** The installer can change the ID and move the bar entry. Requiring it for routine updates breaks the one-command workflow. Changing only the new CLI cannot affect the updater already running.

**Consequences** The archive carries two copies of the UI. Older installations retain their existing IPC target and bar settings. New installations use arzaroth.kiln.
