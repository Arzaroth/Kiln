# DEC-20261230-2f0a4e Stock Basalt and runtime model discovery

**Kind** ADR

**Status** active

**Supersedes** DEC-20261229-7f4765

**Who** The user requested removal of the custom CUDA path and model changes independent of releases. The agent chose how to restore old sessions and settings.

**When** 2026-12-30

**What** Launch only the stock executable. Keep the existing Qwen4 speculative window controls for RTX40 and Ada. Omit the window by default, pass zero for off and allow 2, 4 and 8. Ignore old verifier selections when restoring profiles or reading active sessions. Gaming mode still checks frontend links, stops managed Basalt and blocks new starts until gaming ends. Restart explicitly with fresh credentials.

**Why** The faster isolated reduction did not consistently improve whole requests. Building a separate engine requires a toolchain and adds a second executable to validate and support.

**Where** `Studio.qml` `i18n/en.json` `i18n/fr.json` `crates/kiln-core/src/studio.rs#start` `crates/kiln-core/src/studio/**` `crates/kiln-core/src/stack.rs` `brain/impact.json`

**Tests** `tests/test_studio.py#test_stock_speculation` `tests/qml/drive.qml` `tests/test_binary.py`

**Evidence** The user accepted removal after paired Qwen4 measurements on 2026-12-30. At the same draft window, the custom build showed no consistent advantage across code, prose and a million-token input.

**Revisit** Require repeatable end-to-end gains before introducing another verifier.

**Alternatives** Keeping an experimental switch would retain the maintenance cost.

**Consequences** Existing builds stay on disk but cannot be selected. A running session can still be stopped after an upgrade.
