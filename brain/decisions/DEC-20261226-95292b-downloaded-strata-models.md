# DEC-20261226-95292b Downloaded Strata models

**Kind** Rule

**Status** active

**Who** The maintainer asked for quick access to models that are already downloaded. The agent chose the lookup timing, the context rule and the reuse of the review page.

**When** 2026-12-26

**What** Models lists the Strata variants on disk after the configured one. Their only action opens the existing replacement review and its confirmation. The review starts from the largest supported context up to the current one. The open panel looks them up once and again only when the Strata container or its model changes or on a refresh.

**Why** Switching back to a downloaded model took a search, a variant and a context that always restarted at 8K. The lookup runs Strata's catalog for about two seconds, too long for the inventory that the open panel reads every eight seconds. Replacing a model recreates the service, so it keeps the same token check and confirmation as any other replacement.

**Where** `Models.js` `Engine.qml` `Manager.qml` `AddModel.qml` `crates/kiln-core/src/acquire.rs` `crates/kiln-core/src/catalog.rs` `crates/kiln-core/helpers/strata.py` `crates/kiln/src/main.rs` `i18n/en.json` `i18n/fr.json`

**Tests** `tests/models.test.mjs` covers row order, the context rule and rejected rows. `tests/qml/drive.qml` covers the lookup timing, the confirmation and a failed review. `tests/test_binary.py` and `tests/test_helpers.py` cover the lookup against the catalog in `tests/fake.py`.

**Evidence** On 2026-12-26 the lookup listed both variants on a Strata 0.2.41 deployment in 2.3 seconds, against 0.2 seconds for `kiln list`.

**Revisit** If Strata serves several models or reports its downloaded variants through its status command.
