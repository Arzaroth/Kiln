# DEC-0007 Estimate capacity from the selected artifact

**Kind** Rule

**Status** active

**Who** Recorded in the original register in the maintainer's commit 611a757. Who proposed it is unknown.

**When** 2026-12-14

**What** Use model metadata and local capacity to explain an estimate at a particular context, and keep the assumptions visible.

**Why** A new model can appear through its runtime's catalog without a Kiln release, a separate fit database or another executable.

**Where** `crates/kiln-core/src/catalog.rs#metadata` `crates/kiln-core/src/fit.rs#estimate` `crates/kiln-core/src/fit.rs#capacity` `crates/kiln-core/src/fit.rs#dimensions`

**Tests** `crates/kiln-core/src/tests.rs#memory` checks the estimates, `crates/kiln-core/src/tests.rs#gguf_uses_explicit_attention_widths_and_ignores_truncated_fields` checks GGUF dimensions and `crates/kiln-core/src/tests.rs#catalogs` checks catalog fixtures. `tests/models.test.mjs` checks that memory admission distinguishes host RAM from VRAM.

**Evidence** Original register entry 0007 (611a757, 2026-12-14) first linked the Python catalog and fit modules. Commit 7cab65a moved the links to the Rust files.

**Revisit** When runtimes publish their own fit estimates for every source.

**Alternatives** A separate fit database or another executable.

**Consequences** Estimates are advisory and do not guarantee architecture support or speed. Only a measured storage shortfall blocks installation.
