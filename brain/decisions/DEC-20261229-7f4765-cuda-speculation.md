# DEC-20261229-7f4765 Qwen4 verification on Ada

**Kind** ADR

**Status** superseded

**Who** The user requested custom CUDA kernels and speculative decoding in the compact launcher and raised gaming interference. The agent chose the accelerator, model scope, guard and defaults.

**When** 2026-12-29

**What** Leave the engine's speculative window alone by default. Allow an explicit off setting and widths 2, 4 and 8 on managed RTX40 and Ada Qwen4 builds. Offer the separate two-pass greedy verifier only on RTX40 with Qwen4. Verify the pinned source and compare CUDA graph replay with both a serial reference and the stock sampler before building. Keep the original binary and require a separate start confirmation. Gaming mode stops managed Basalt after the same frontend checks as Stop. Block managed launches and builds until gaming ends. Let the user restart Basalt explicitly because its unit and credentials expire on stop.

**Why** Basalt owns draft generation and acceptance. The SM 89 verifier's single-block greedy reduction underuses the GPU on wide rows. A per-verifier scratch allocation keeps both kernels safe across graph replays and concurrent sessions. Comparing token choices catches tie-breaking errors. Local compilation avoids shipping a toolkit or changing graphics settings.

**Where** `Studio.qml` `i18n/en.json` `i18n/fr.json` `crates/kiln-core/src/studio.rs` `crates/kiln-core/src/studio/cuda.rs` `crates/kiln-core/src/studio/cuda/kiln_pick.cu` `crates/kiln-core/src/studio/cuda/verify.patch` `crates/kiln-core/src/stack.rs` `brain/impact.json`

**Tests** `crates/kiln-core/src/studio/cuda/parity.cu` `tests/test_studio.py` `tests/qml/drive.qml` `tests/test_binary.py`

**Evidence** The pinned [Basalt RTX40 verifier](https://github.com/FahadAlAlawi/Basalt-RTX40/blob/1ed0b395ed711d4e206f1166fa55d2c88d2397e6/src/models/qwen4exp/decode/verify/record_head.cpp) records a greedy draw and leaves request-specific resampling to the engine. A live RTX 4080 SUPER test matched all synthetic token IDs including ties and nonfinite scores. It measured only the selection step.

**Revisit** Recheck the patch, allocator layout and supported speculative windows when updating engine pins or packs. Require separate parity tests before extending to another architecture.

**Alternatives** An HTTP proxy cannot reliably verify drafts against raw model logits. Replacing the default engine would remove the user's fallback.

**Consequences** The optional build needs CUDA development tools, disk space and compilation time. Greedy selection latency can improve without an observable improvement in whole-request performance.
