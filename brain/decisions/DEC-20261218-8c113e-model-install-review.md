# DEC-20261218-8c113e Install a model only from a revalidated preview

**Kind** Rule

**Status** active

**Who** The confirmation invariant was recorded in the maintainer's commit b57a947. Who chose the preview token design is unknown.

**When** 2026-12-14

**What** Install a catalog model only with the token from its preview. Recompute the plan under the install lock, refuse the install if the token, endpoint or disk verdict changed, and keep the reviewed GGUF file handle or Modelfile contents.

**Why** AGENTS.md requires confirming setup and rechecking the target at confirmation time. A tag can replace an existing model of the same name, and the token covers observed metadata and the resolved settings of affected Compose services.

**Where** `crates/kiln-core/src/acquire.rs#prepare` `crates/kiln-core/src/acquire.rs#install` `AddModel.qml#apply`

**Tests** `tests/test_binary.py#test_import_source_and_deployment_changes` and `tests/test_binary.py#test_reject_invalid_imports_before_install` refuse changed or invalid sources. `tests/test_binary.py#test_inflight_cancel` covers cancellation during an install. `tests/qml/drive.qml` exercises selection, confirmation, cancellation and retry in the panel.

**Evidence** Commit a0e4bae added preview and revalidation on 2026-12-14. Commit c43d030 kept the reviewed file handles and Modelfile contents. The token behavior is described in brain/features/add-model.md.

**Revisit** When a provider offers content-addressed installs that make a separate token unnecessary.
