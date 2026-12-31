# DEC-20261231-7ff298 Automatic engine selection

**Kind** ADR

**Status** active

**Who** The user requested automatic engine choice for current and future models without maintaining a preference list. The agent chose the matching rules, local pins and fallback order.

**When** 2026-12-31

**What** Open the compact launcher in Auto. Group discovered runtime IDs, downloaded Strata variants and compatible Basalt packs by model family. Keep the concrete endpoint or build and exact variant for every operation. Prefer an explicit pin, then installed candidates and their most recent measured decode rate on this GPU. Manual engine selection narrows the picker for the session.

**Why** Different engines advertise different quantizations and names. Fit and speed depend on the machine. A fixed engine table cannot account for either. Changing a selection must preserve confirmations and must never mutate an external server.

**Where** `Studio.qml#chooseModel` `Manager.qml#openDownload` `Models.js#modelFamily` `Models.js#engineChoices` `Models.js#automaticModels` `i18n/en.json` `i18n/fr.json` `brain/impact.json` `crates/kiln-core/src/studio/bench.rs#measure`

**Tests** `tests/models.test.mjs` exercises matching, priorities and history. `tests/qml/drive.qml` drives the launcher, pinning and manual mode. `tests/test_studio.py` checks the GPU identity.

**Evidence** `crates/kiln-core/src/studio/bench.rs#measure` stores the endpoint identity, settings, GPU name and median throughput. Existing model selection and replacement keep separate confirmation boundaries.

**Revisit** Prefer publisher-supplied stable family identifiers when endpoints and local packs expose them consistently.

**Alternatives** An engine table requires maintenance for each model. Trying every engine on discovery would allocate memory or download files without confirmation.

**Consequences** An unfamiliar spelling may stay separate. Recognized variants may differ in quality. The launcher shows the selected variant and engine before launch. Pins are local to the user.
