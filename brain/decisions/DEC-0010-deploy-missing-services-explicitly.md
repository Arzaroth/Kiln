# DEC-0010 Deploy missing services explicitly

**Kind** Rule

**Status** active

**Who** Recorded in the original register in the maintainer's commit b72f3fc. Who proposed it is unknown.

**When** 2026-12-14

**What** Keep the service catalog aligned with the bundled Compose template and the four managed service identities. Review the selected service and any missing router together. Only edit a template that can be reproduced exactly. Retain partial deployments for inspection and retry.

**Why** Existing custom definitions stay under the operator's control. A retained partial deployment lets the operator inspect it and lets a retry target only the missing services.

**Where** `AddService.qml#review` `AddService.qml#apply` `crates/kiln-core/src/services.rs#install` `crates/kiln-core/src/services.rs#Settings.read` `crates/kiln-core/src/stack.rs#SERVICES` `crates/kiln-core/src/stack.rs#initialize` `crates/kiln-core/templates/compose.yaml` `crates/kiln-core/templates/litellm.yaml`

**Tests** `tests/test_binary.py#test_services`, `tests/test_binary.py#test_service_prerequisites`, `tests/test_binary.py#test_service_rechecks_and_health` and `tests/test_binary.py#test_new_stack_from_bar` cover first deployment, conflicts, rechecks and failed health checks. `tests/models.test.mjs` checks that the catalog requires unique identities, a review token and usable settings.

**Evidence** Original register entry 0010 (b72f3fc, 2026-12-14). Commit a4221e7 added the template and initialization, 0f84c67 and 7ce473e added deployment and review, and 51970e2 preserved reviewed inputs across template changes.

**Revisit** When Kiln manages a fifth service or supports custom templates.
