# DEC-20261224-90a5c3 Per layer cache heads

**Kind** Rule

**Status** active

**Who** Agent default, chosen while adding Mistral 5 support at the maintainer's request.

**When** 2026-12-24

**What** When the published metadata has no single KV head count, read the first 2 MiB of the selected artifact from its registry and sum the KV heads of every layer. Use the 128, 256 or 512 KiB per token rule if that header is also unusable or if the list comes with a sliding window.

**Why** Mistral 5 Nano caches attention in 9 of its 41 layers and publishes a list of heads. Ollama's page shortens the list and the GGUF repositories have no config.json. The fallback rule gave 64 GiB of cache at 128K instead of about 1.1 GiB. Gemma 4 also publishes a list, but most of its layers cache only a 1024 token window. Summing them gave 210 GiB for `gemma4:31b` at 128K.

**Where** `crates/kiln-core/src/catalog.rs#header` `crates/kiln-core/src/catalog.rs#remote` `crates/kiln-core/src/fit.rs#header`

**Tests** `crates/kiln-core/src/tests.rs#gguf_counts_cache_heads_per_layer` checks both list encodings and a truncated list. `crates/kiln-core/src/tests.rs#gguf_does_not_measure_per_layer_heads_with_a_sliding_window` checks the window exception. `crates/kiln-core/src/tests.rs#catalogs` checks the registry fallback.

**Evidence** On 2026-12-24 the header of `mistral-5-nano:95b-a7b-q4_K_M` gave 9216 bytes per token. Strata 0.2.41 lists 10240 for its own build of the model.

**Revisit** When a registry publishes per-layer dimensions or an architecture needs a cache that grows outside the attention heads.
