# DEC-20261224-a9692e Strata preset per model

**Kind** Rule

**Status** active

**Who** Agent default, chosen after a Mistral 5 install failed on the maintainer's deployment.

**When** 2026-12-24

**What** When Kiln replaces the Strata model, set PRESET to a name built from the family and variant. Replace an existing PRESET value and add the key when it is missing.

**Why** Strata stores each launch under its preset and stops with code 6 if the saved launch belongs to another model. With the image's default preset, `docker`, every replacement failed and Kiln restored the previous model.

**Where** `crates/kiln-core/src/reconfigure.rs#select`

**Tests** `crates/kiln-core/src/tests.rs#edits` checks adding and replacing the preset.

**Evidence** On 2026-12-24 Strata 0.2.41 refused to start `nemochonk-compact` under the saved launch of `qwen3.8-flash-next-iq2_xs`. Strata 0.2.31 has the same check, added for https://github.com/Niko1221/Strata/issues/7911.

**Revisit** When the Strata image names a launch after its model by default.
