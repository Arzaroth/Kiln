# DEC-20261218-aed119 Check service and model identity before mutation

**Kind** Rule

**Status** active

**Who** The invariant was recorded in the maintainer's commit f5de61d. Who proposed it is unknown.

**When** 2026-12-14

**What** Address containers by Compose service identity and model targets by validated runtime ID. Confirmations carry the reviewed container ID, the CLI checks it again before starting or stopping a service, and gaming mode restores the same containers it paused.

**Why** A selection or container can change between review and dispatch, and AGENTS.md requires validating targets before mutation so a stale confirmation cannot act on another service or model.

**Where** `crates/kiln-core/src/runtime.rs#target` `crates/kiln-core/src/runtime.rs#manage` `crates/kiln-core/src/stack.rs#control` `crates/kiln-core/src/stack.rs#gaming` `Models.js#managedCommand` `Engine.qml#confirm`

**Tests** `tests/test_binary.py#test_services` refuses a changed expected ID and checks gaming mode. `tests/test_binary.py#test_models` covers model targets. `tests/models.test.mjs` rejects malformed snapshots and substituted identities.

**Evidence** The AGENTS.md invariant dates from f5de61d (2026-12-14). Commit e304a04 preserved service identities across gaming mode, ac56cff verified identity at dispatch and d451531 required string identities, all on 2026-12-14.

**Revisit** When Compose exposes a stable identity that survives recreation.
