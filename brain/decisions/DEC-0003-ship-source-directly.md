# DEC-0003 Ship source directly

**Kind** ADR

**Status** active

**Who** Recorded in the original register in the maintainer's commit b57a947. Who proposed it is unknown.

**When** 2026-12-14

**What** Load the widget's QML and its JavaScript helper directly from the repository, with a module descriptor beside them, so Omarchy can install the checkout as a native plugin.

**Why** This supports native plugin installation and loading the widget without compiling it.

**Where** `qmldir` `Widget.qml` `Manager.qml` `Engine.qml` `AddModel.qml` `AddService.qml` `ImageUpdates.qml` `Models.js`

**Tests** `tests/run.sh` validates the checkout with Omarchy's plugin validator and loads it through a link in a temporary shell configuration. `tests/qml/run.sh` loads the same sources in Qt with stub shell modules. `tests/distribution.sh` checks that the staged widget carries the same `qmldir`.

**Evidence** Original register entry 0003 (b57a947, 2026-12-14) first gave a small, reproducible release archive without a runtime build step as the reason. Commit 7cab65a replaced that wording when the Rust CLI arrived. Commit e310cf8 added `qmldir` because Quickshell synthesizes a descriptor and warns for plugin directories outside its config root. The retired register cited `scripts/package.sh` as the archive.

**Revisit** If Omarchy requires compiled or packaged plugins.

**Alternatives** The original wording implies that a runtime build step was set aside. No other options are recorded.

**Consequences** Every QML and JavaScript file must stay loadable as shipped. Releases stage the same files under a content-addressed directory, see DEC-0006.
