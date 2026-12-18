# DEC-0001 Kiln

**Kind** Rule

**Status** active

**Who** Recorded in the original register in the maintainer's commit b57a947. Who proposed the name and the ID rule is unknown.

**When** 2026-12-14

**What** Name the widget Kiln. Keep the plugin ID stable for IPC and bar placement, with the widget module name and IPC target equal to the manifest ID.

**Why** A kiln is a place to warm something up, and the name describes bringing a local model into memory. A stable ID keeps IPC callers and the saved bar placement working.

**Where** `manifest.json` `Widget.qml#moduleName` `icon.svg`

**Tests** `tests/qml/drive.qml` reaches the panel through the info IPC target derived from the module name. `tests/distribution.sh` checks that installs, upgrades and downgrades leave exactly one Kiln bar entry. `tests/run.sh` validates the plugin tree with Omarchy's plugin validator. No test compares the module name with the manifest ID directly.

**Evidence** Original register entry 0001, added in b57a947 on 2026-12-14 together with `icon.svg`, the kiln drawing shown at the top of the README. Commit 8567609 named the widget Kiln the same day and kept the imported ID `arzaroth.local-models`, which the handbook then called the stable ID. Commit 0797a05 changed the ID to `arzaroth.kiln` on 2026-12-16 and ab6c221 added an installer migration that keeps the bar position. The retired register cited `manifest.json` as the plugin identity.

**Revisit** When the plugin is renamed again or Omarchy supports ID aliases.
