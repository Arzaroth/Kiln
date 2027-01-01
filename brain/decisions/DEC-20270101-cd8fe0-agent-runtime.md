# DEC-20270101-cd8fe0 Agent runtime

**Kind** ADR

**Status** active

**Who** The user requested Odysseus, managed llama.cpp, Ajax and tool routing while keeping model choice dynamic. The agent chose the archive build, directory, tuning defaults, relay and optional external router. After reproducing the split-file issue in PR #31, the agent grouped shards under the first file to preserve existing pins.

**When** 2027-01-01

**What** Reuse the single managed engine slot and reserve `kiln-llama` while active. Discover local GGUFs, require the entire numbered shard set at confirmation and group related files in models.json. Bundle a verified Ajax profile. Expose context, port and optional MTP controls in the compact launcher. Give Odysseus one real model ID through a private socket link. Accept two explicitly configured Jeff adapter names for tool and thinking decisions.

**Why** A base alone omits the trained adapter. Independent launch rows for its components can start the wrong model. Odysseus identifies Ajax by name and probes local servers without a token. The forwarding service supplies the token inside the chat network namespace. An optional loopback router can serve different engines without binding the model catalog to one publisher.

**Where** `Studio.qml#selectEngine` `Models.js#engineChoices` `i18n/en.json` `i18n/fr.json` `brain/impact.json` `crates/kiln-core/src/studio.rs#start` `crates/kiln-core/src/studio/packs.rs#identity` `crates/kiln-core/src/studio/llama.rs#models` `crates/kiln-core/src/studio/llama.json` `crates/kiln-core/src/studio/bench.rs#launch` `crates/kiln-core/src/studio/front.rs#relay` `crates/kiln-core/src/clients.rs#complete` `crates/kiln-core/src/runtime.rs#endpoints`

**Tests** `tests/test_studio.py` covers installation, component identity, missing and replaced shards, discovery, stop and authenticated relay restrictions. `tests/models.test.mjs` and `tests/qml/drive.qml` cover pinning, tuning and selection.

**Evidence** [Ajax GGUF](https://huggingface.co/pewdsiepie/Ajax-9B-GGUF) specifies the LoRA and MTP recipe. [Odysseus model detection](https://github.com/odysseus-dev/odysseus/blob/a2aa081b2592fb7a5f2394a5f60399222e9b6304/src/ajax_model.py) and [tool routing](https://github.com/odysseus-dev/odysseus/blob/a2aa081b2592fb7a5f2394a5f60399222e9b6304/src/spec_router.py) define the integration points.

**Revisit** Review runtime and CUDA compatibility on archive upgrades and router isolation if Odysseus adds authenticated discovery.

**Alternatives** A fixed engine table requires a release for each new variant. Host networking would expose unrelated local services. Automatic router installation would introduce another Python and model deployment on machines that may lack the memory to run it.

**Consequences** Linux x86-64 with NVIDIA and user systemd is required for this managed build. The user supplies compatible local component sets. Optional router setup, resource usage and lifecycle remain separate from the managed server.
