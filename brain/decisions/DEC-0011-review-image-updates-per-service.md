# DEC-0011 Review image updates per service

**Kind** Rule

**Status** active

**Who** Recorded in the original register in the maintainer's commit 7340b8a. Who proposed it is unknown.

**When** 2026-12-14

**What** Keep registry checks independent of Kiln releases. Query only the four supported public repositories for explicit service versions. Preserve the variant and major version, require confirmation before changing a service and preserve existing volumes.

**Why** A previous local image can restore a version, while application data may need a separate backup, so the rollback decision stays with the operator.

**Where** `crates/kiln-core/src/services/registry.rs#split` `crates/kiln-core/src/services/registry.rs#newer` `crates/kiln-core/src/services/registry.rs#versions` `crates/kiln-core/src/services/images.rs#replace_image` `ImageUpdates.qml#review` `Engine.qml#checkImages`

**Tests** `crates/kiln-core/src/services/images/tests.rs#stable_tags_and_pagination` checks tag filtering and pagination against a fixture registry. `tests/test_binary.py#test_image_updates_and_rollbacks`, `tests/test_binary.py#test_image_deployment_guards` and `tests/test_binary.py#test_image_recovery` cover confirmation, rollback and recovery. `tests/models.test.mjs` checks that offers follow the exact container.

**Evidence** Original register entry 0011 (7340b8a, 2026-12-14). Implemented in 0e77f24, 4f15521 and 170c9cd. Commit f8e559c kept recreation on the reviewed release line.

**Revisit** When a supported image changes its tag scheme or Kiln can back up application data.
