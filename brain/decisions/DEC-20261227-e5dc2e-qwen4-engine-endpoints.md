# DEC-20261227-e5dc2e Qwen4 engine endpoints

**Kind** ADR

**Status** active

**Who** The user requested Qwen4, Basalt variants and Strata support. The agent chose the loopback integration, Compact as the Qwen4 starter and the picker bound.

**When** 2026-12-27

**What** Offer Qwen4 Compact alongside Flash Next in the Strata template. Keep the existing selection by default, give Compact its own preset and select a matching route on fresh setup. Allow powers of two from 2048 through 1048576 in the picker and require the exact Strata variant to offer the context. Recognize standalone Strata and Basalt servers, including RTX40, Ada and Ampere, through explicit loopback kinds. Read live context and residency, validate control targets again and require a matching response.

**Why** Picking a model before deployment avoids an unrelated download. Strata exposes a different set of contexts per build. The standalone APIs supply model identity, context and load state without granting access to engine files. The Compose catalog requires an actual service and must never target a standalone endpoint. Adapters share a base and cannot confirm independent residency.

**Where** `crates/kiln-core/src/runtime.rs#engine_model` `crates/kiln-core/src/runtime.rs#manage` `crates/kiln-core/src/acquire.rs#endpoint` `crates/kiln-core/src/catalog.rs#supported_context` `crates/kiln-core/src/services.rs#configured_manifest` `crates/kiln-core/src/stack.rs#initialize_with` `Models.js` `AddModel.qml` `AddService.qml` `i18n/en.json` `i18n/fr.json` `brain/impact.json`

**Tests** `tests/test_binary.py` `tests/fake.py` `tests/models.test.mjs` `tests/qml/drive.qml` cover fresh and existing templates, unsupported context, loopback auth, adapter actions, state changes and confirmation.

**Evidence** User request in the Kiln session on 2026-12-28 local time. [Strata family](https://github.com/Niko1221/Strata/blob/v0.2.41/terminal/strata_control/qwen4_family.py), [context choices](https://github.com/Niko1221/Strata/blob/v0.2.41/terminal/strata_control/qwen4_fit.py), [Basalt router](https://github.com/jesdga95/basalt/blob/main/docs/configuration/models.md) and [Strata API](https://github.com/Niko1221/Strata/blob/main/docs/DETAILS.md).

**Revisit** When control replies, context limits or model names change, or a supported deployment contract exists for Basalt packs.

**Alternatives** Generic OpenAI discovery lacks load controls. Managing fork binaries or injecting tuning flags would couple Kiln to GPU-specific builds and server configuration.

**Consequences** The operator owns standalone startup and tuning. Existing LiteLLM routes may need adjustment. Older servers without state metadata retain launch only.
