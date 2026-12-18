# DEC-0008 Ship a Rust executable and update the installed components together

**Kind** ADR

**Status** active

**Who** Recorded in the original register in the maintainer's commit 7cab65a. Who proposed it is unknown.

**When** 2026-12-14

**What** Build the CLI as a Rust workspace that uses Selvedge. Keep the widget usable from a direct Git checkout and package its staged module with each platform binary. A user initiates network checks and confirms upgrades.

**Why** The CLI can share Selvedge's release selection, cache, ownership checks and desktop installation support, and the host needs no interpreter for model management.

**Where** `Cargo.toml` `Cargo.lock` `crates/kiln/Cargo.toml` `crates/kiln-core/Cargo.toml` `crates/kiln/src/project.rs#KILN` `crates/kiln/src/project.rs#apply` `scripts/build.sh` `scripts/package.sh` `scripts/install-core.sh` `crates/kiln-core/helpers/wire.py` `crates/kiln-core/helpers/route.py` `crates/kiln-core/helpers/strata.py`

**Tests** `crates/kiln/src/project/tests.rs` checks that a release payload replaces only the widget, refreshes only the managed binary digest and distinguishes an unpublished platform from a failed check. `tests/distribution.sh` checks reproducible archives, checksums and ownership migration. `tests/test_helpers.py` runs the in-container helpers.

**Evidence** Original register entry 0008 (7cab65a, 2026-12-14). Commit 846e94a introduced the workspace and Selvedge contract, 01babae replaced the host Python backend and 32efd3b packaged native releases. Builds pass `--locked`, so `Cargo.lock` fixes dependency versions. The retired register cited `scripts/package.sh` as the archive.

**Revisit** When Selvedge changes its payload contract or the helpers no longer need container interpreters.

**Alternatives** The Python CLI that preceded the port needed a host interpreter. No other options are recorded.

**Consequences** The private network and Strata catalog still rely on the interpreters and libraries inside the existing containers. The CLI and an installed widget update together, and a CLI-only install stays CLI-only.
