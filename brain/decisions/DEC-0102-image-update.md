# DEC-0102 Stop an image update batch on the first failure

**Kind** Rule

**Status** active

**Who** Original decision maker unknown. Codex recorded the surviving evidence on 2026-12-18.

**When** 2026-12-15

**What** Apply only the confirmed plan in update_all. Finish the health check for each service before proceeding. Stop at the first failure.

**Why** An image change may migrate data. Restoring an old image cannot undo that migration, so the operator decides how to recover.

**Where** `crates/kiln-core/src/services/images.rs`

**Tests** `tests/test_binary.py`

**Evidence** [Original decision 0012](DEC-0012-stop-a-batch-at-the-first-failed-service.md), recorded in the retired register on 2026-12-15.

**Revisit** When the deployment can restore application data as well as images.
