# DEC-20261218-9a6ea7 Publish Kiln under the MIT licence

**Kind** Rule

**Status** active

**Who** The licence arrived with the plugin imported in the maintainer's commit 396b70e, and the roadmap lists an independent MIT plugin. Who chose MIT is unknown.

**When** 2026-12-14

**What** License the widget and CLI under MIT for Kiln contributors, declare it in the plugin manifest and the Cargo workspace, and ship the licence text in every archive and staged widget.

**Why** The history records the choice but not the reason, so the rationale is unknown.

**Where** `LICENSE` `manifest.json` `Cargo.toml`

**Tests** No test checks the licence. `scripts/package.sh` and `scripts/stage-widget.sh` copy LICENSE into each archive and staged widget and fail if it is missing.

**Evidence** LICENSE and the manifest licence field date from the initial import 396b70e on 2026-12-14, so the original choice may be older than this repository. Commit b57a947 listed the independent MIT plugin under the M0 milestone and 846e94a declared MIT for the Cargo workspace.

**Revisit** When a dependency or contribution requires a different licence.
