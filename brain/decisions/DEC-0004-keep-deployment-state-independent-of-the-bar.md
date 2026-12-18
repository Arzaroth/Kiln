# DEC-0004 Keep deployment state independent of the bar

**Kind** ADR

**Status** active

**Who** Recorded in the original register in the maintainer's commit f5de61d. Who proposed it is unknown.

**When** 2026-12-14

**What** Keep deployment state and operations in the standalone CLI, which works without a graphical shell. The bar is one client. Retain the adopted Compose project name and keep display names and estimated budgets in a private profile.

**Why** Retaining the adopted Compose project name keeps its volumes, network and service labels. A private profile can change display names and estimated budgets without publishing workload data.

**Where** `crates/kiln/src/main.rs#execute` `crates/kiln-core/src/stack.rs#adopt` `crates/kiln-core/src/runtime.rs#profiles`

**Tests** `tests/test_binary.py#test_adopt` adopts an existing project in place, and the rest of `tests/test_binary.py` drives the CLI without a graphical shell.

**Evidence** Original register entry 0004 (f5de61d, 2026-12-14) first named the Python CLI. Commit 7cab65a changed it to the standalone CLI after the Rust port. Commit ccf0d0d distributed the headless CLI independently of the bar.

**Revisit** When another client needs deployment state that the CLI does not expose.

**Alternatives** The entry implies that bar-owned deployment state and a renamed Compose project were set aside. No other options are recorded.

**Consequences** The widget reads the CLI snapshot and keeps native views when the CLI is missing. Adoption needs an explicit Compose project name.
