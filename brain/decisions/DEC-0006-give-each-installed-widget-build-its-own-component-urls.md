# DEC-0006 Give each installed widget build its own component URLs

**Kind** Rule

**Status** active

**Who** Recorded in the original register in the maintainer's commit 1f104d6. Who proposed it is unknown.

**When** 2026-12-14

**What** Stage the widget module in a `ui-<digest>` directory computed from its manifest, module descriptor, QML, JavaScript and translations, and point the installed root manifest at that directory.

**Why** A running Quickshell can reuse compiled QML after the installer replaces a file, and Omarchy can reuse the registered widget when its entry point stays the same. Changing the directory of the whole module keeps the plugin ID and placement stable and allows upgrades between builds of the same version.

**Where** `scripts/stage-widget.sh` `scripts/install.sh#install_plugin`

**Tests** `tests/distribution.sh` checks the digest directory and changed widget paths on same-version upgrades.

**Evidence** Original register entry 0006 (1f104d6, 2026-12-14). Commit 5ea6013 implemented fresh URLs the same day.

**Revisit** When Quickshell reloads replaced components or Omarchy re-registers a changed entry point.
