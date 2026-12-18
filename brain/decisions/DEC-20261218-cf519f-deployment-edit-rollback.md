# DEC-20261218-cf519f Back up deployment edits and restore them on failure

**Kind** Rule

**Status** active

**Who** Implemented in the maintainer's commit 7da8f42. Who chose the backup and restore policy is unknown.

**When** 2026-12-14

**What** Before replacing a Strata selection or adding a WebUI route, check the service identity and file contents, save the previous YAML beside it with the suffix .kiln-backup, and on failure or cancellation restore it and recreate the service unless the file changed in the meantime.

**Why** A failed or cancelled change should leave the deployment as it was, while a concurrent edit by the operator must not be overwritten by automatic restoration.

**Where** `crates/kiln-core/src/reconfigure.rs#apply` `crates/kiln-core/src/reconfigure.rs#verify` `crates/kiln-core/helpers/route.py`

**Tests** `crates/kiln-core/src/tests.rs#edits` checks the YAML changes. `tests/test_binary.py#test_cancel` restores the original Compose file after SIGTERM during recreation. `tests/test_helpers.py#test_route` checks the route readback.

**Evidence** Commit 7da8f42 added staged Strata selections and routes with service rollback on 2026-12-14. Commit 68bdcf3 revalidated Compose settings and waited for recreation before rollback. The behavior is described in brain/features/add-model.md.

**Revisit** When the deployment keeps versioned configuration that replaces the single backup file.
