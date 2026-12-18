# DEC-0009 Sample model memory on hover

**Kind** Rule

**Status** active

**Who** Recorded in the original register in the maintainer's commit fbc31a5. Who proposed it is unknown.

**When** 2026-12-14

**What** Request a snapshot when the user hovers over the bar icon. Use only model allocations or identified inference processes, and keep unknown values visible.

**Why** This keeps the bar compact and avoids background runtime queries while the panel is closed. Visible unknowns let users distinguish an incomplete reading from an idle runtime.

**Where** `Widget.qml#memoryText` `Engine.qml#sampleMemory` `Models.js#modelMemory` `crates/kiln-core/src/runtime.rs#strata_memory` `crates/kiln-core/src/runtime.rs#inventory`

**Tests** `tests/test_binary.py#test_live_memory` separates model allocations from disk size and unrelated processes. `tests/models.test.mjs` checks that bar totals count live local allocations once per endpoint. `tests/qml/drive.qml` checks hover sampling while closed and partial readings.

**Evidence** Original register entry 0009 (fbc31a5, 2026-12-14). Implemented in d1659ff and bbf8823 the same day, with partial alias handling in d76db50 and cold hover classification in 905c4db.

**Revisit** When runtimes push memory events or the bar can show a live reading without polling.
