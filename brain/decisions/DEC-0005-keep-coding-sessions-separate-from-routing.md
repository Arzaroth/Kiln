# DEC-0005 Keep coding sessions separate from routing

**Kind** ADR

**Status** active

**Who** Recorded in the original register in the maintainer's commit f5de61d. Who proposed it is unknown.

**When** 2026-12-14

**What** Connect each OpenCode or Pi session to one chosen runtime model for the lifetime of the client through a loopback bridge with a temporary token that accepts only chat completions. Open WebUI and other existing applications keep their routing policy.

**Why** An alias may have remote fallbacks, so a routed alias must not stand in for a local model. The bridge also keeps the real base URL and provider credential out of agent configuration.

**Where** `crates/kiln-core/src/clients.rs#launch` `crates/kiln-core/src/clients.rs#complete` `crates/kiln-core/src/clients.rs#native_target`

**Tests** `tests/test_binary.py#test_clients` checks the scoped sessions. `tests/models.test.mjs` checks that Run keeps paired targets scoped to the chosen harness.

**Evidence** Original register entry 0005 (f5de61d, 2026-12-14). The same commit added the AGENTS.md rule restricting the bridge to loopback, one model, a temporary token and chat completions. Commit 5996e0b scoped sessions to a single runtime model and 43a955c moved the bridge to Rust.

**Revisit** When a client needs routed fallbacks or an API other than chat completions.

**Alternatives** The entry implies that sending coding sessions through the alias router was set aside. No other options are recorded.

**Consequences** Tool, context and streaming support depend on the chosen runtime. The bridge closes with the client.
