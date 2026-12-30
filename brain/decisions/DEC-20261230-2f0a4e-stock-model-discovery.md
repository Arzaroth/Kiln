# DEC-20261230-2f0a4e Stock Basalt and runtime model discovery

**Kind** ADR

**Status** active

**Supersedes** DEC-20261229-7f4765

**Who** The user requested removal of the custom CUDA path and model changes independent of releases. The agent chose the local file format, cache options, compatibility defaults and how to restore old sessions and settings.

**When** 2026-12-30

**What** Launch only the stock executable. Keep the existing Qwen4 speculative window controls for RTX40 and Ada. Omit the window by default, pass zero for off and allow 2, 4 and 8. Ignore old verifier selections when restoring profiles or reading active sessions. Gaming mode still checks frontend links, stops managed Basalt and blocks new starts until gaming ends. Restart explicitly with fresh credentials. Allow Q4_0 and streamed caches with 32k resident tokens on RTX40 Qwen4. Discover trusted local packs on demand and merge user additions from models.json with bundled Basalt downloads and Strata variants. Bind confirmations to the catalog selection and local file identity.

**Why** The faster isolated reduction did not consistently improve whole requests. Building a separate engine requires a toolchain and adds a second executable to validate and support. Streaming enabled a full million-token input on the test GPU. Models change independently of the launcher. Download digests and model-specific presets remain necessary when adding entries locally.

**Where** `AddService.qml` `Models.js` `crates/kiln-core/src/services.rs#choices` `crates/kiln-core/src/catalog.rs#additions` `crates/kiln-core/src/studio/packs.rs` `crates/kiln-core/src/reconfigure.rs#preset` `Studio.qml` `i18n/en.json` `i18n/fr.json` `crates/kiln-core/src/studio.rs#start` `crates/kiln-core/src/studio/**` `crates/kiln-core/src/stack.rs` `brain/impact.json`

**Tests** `tests/models.test.mjs` `tests/test_studio.py#test_stock_speculation` `tests/qml/drive.qml` `tests/test_binary.py`

**Evidence** The user accepted removal after paired Qwen4 measurements on 2026-12-30. At the same draft window, the custom build showed no consistent advantage across code, prose and a million-token input.

**Revisit** Require repeatable end-to-end gains before introducing another verifier.

**Alternatives** Keeping an experimental switch would retain the maintenance cost. Fetching a central model list on each panel open would make local selection depend on a network service.

**Consequences** Existing builds stay on disk but cannot be selected. A running session can still be stopped after an upgrade. Users supply correct Strata IDs and trust local-only files. No additional downloads happen on refresh.
