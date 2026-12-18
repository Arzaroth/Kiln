# DEC-20261218-212cd6 Migrate the previous widget ID in its bar position

**Kind** Rule

**Status** active

**Who** Implemented in the maintainer's commits 0797a05 and ab6c221. Who requested the rename is unknown.

**When** 2026-12-16

**What** Use arzaroth.kiln as the plugin and IPC ID. The installer and uninstaller recognize the previous ID arzaroth.local-models, reuse or rename a single existing bar entry at the same section and index with its options, refuse multiple Kiln entries and restore the previous entry and directory when activation fails.

**Why** AGENTS.md requires preserving existing installs when the ID changes, so an upgrade leaves exactly one Kiln entry where the user placed it. The reason for changing the ID itself is unknown.

**Where** `scripts/install.sh#find_widget` `scripts/install.sh#capture_bar` `scripts/install.sh#restore_bar` `scripts/install.sh#uninstall_widget` `crates/kiln/src/project.rs#OMARCHY`

**Tests** `tests/distribution.sh` covers migration from both IDs, retries, downgrades to older archives, rollback after bar changes and uninstall recovery.

**Evidence** Commit 0797a05 renamed the plugin and IPC targets on 2026-12-16 and ab6c221 added the migration. Commits 88ba800 through e3a194e on feature/model-run hardened rollback and bar reconciliation before 10a201f merged them. The README section on upgrading from arzaroth.local-models covers Git installs. [DEC-0001](DEC-0001-kiln.md) still states that the existing ID stays stable.

**Revisit** When no supported release still installs arzaroth.local-models.
