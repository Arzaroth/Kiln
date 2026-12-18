# DEC-20261218-c5e9c1 Restrict runtime transport to known endpoints

**Kind** ADR

**Status** active

**Who** Implemented in the maintainer's commits 1ea929b, ab1f6a8 and c40cc74. Who proposed the restriction is unknown.

**When** 2026-12-14

**What** Reach Compose runtimes only through the helper run inside the deployment's container, which talks to the internal ollama or strata host and sends STRATA_API_KEY only to Strata. Reach loopback endpoints directly on 127.0.0.1 with proxies and redirects disabled.

**Why** Runtime requests carry model data and credentials. Limiting the helper to the two internal hosts keeps credentials scoped to the Strata service, and disabling proxies and redirects keeps loopback requests on the local machine.

**Where** `crates/kiln-core/src/wire.rs#request` `crates/kiln-core/helpers/wire.py#request`

**Tests** `tests/test_helpers.py#test_ollama_does_not_receive_a_strata_key` checks credential scoping and `tests/test_helpers.py#test_wire` checks streaming through the helper. `tests/test_binary.py#test_loopback` drives a loopback endpoint.

**Evidence** Commit 1ea929b added the helper on 2026-12-14. Commit ab1f6a8 removed its loopback port targets and the KILN_UPSTREAM_KEY header the same day, and c40cc74 tested that credentials stay with Strata. The network path is described in brain/features/runtimes.md.

**Revisit** When a runtime needs another internal host or Kiln gains its own route to the private network.

**Alternatives** Before ab1f6a8 the helper also accepted a loopback port and forwarded KILN_UPSTREAM_KEY to it. No other options are recorded.

**Consequences** LiteLLM must keep running to provide the container network, and Strata credentials must be present there as STRATA_API_KEY. Other loopback servers use endpoints.json.
