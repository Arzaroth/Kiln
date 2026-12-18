# DEC-0012 Stop a batch at the first failed service

**Kind** Rule

**Status** active

**Who** Recorded in the original register in the maintainer's commit 4da6230. Who proposed it is unknown.

**When** 2026-12-15

**What** Review the exact list once and reuse each service's image checks and recovery path. Finish one health check before restarting another service and stop at the first failure. Keep successful updates in place.

**Why** Keeping successful updates lets the operator decide which services to restore after a failure, and reverting an image cannot undo a data migration.

**Where** `crates/kiln-core/src/services/images.rs#update_all` `crates/kiln-core/src/services/images.rs#apply_one` `ImageUpdates.qml#reviewAll` `Models.js#imageBatch`

**Tests** `tests/test_binary.py#test_image_batch_stops_on_failure`, `tests/test_binary.py#test_image_batch_review` and `tests/test_binary.py#test_image_batch_retry_preserves_pending_rollback`.

**Evidence** Original register entry 0012 (4da6230, 2026-12-15). Implemented in c1e631c and 854ce5e the same day. [DEC-0102](DEC-0102-image-update.md) restates the rule for the batch updater.

**Revisit** When the deployment can restore application data as well as images.
