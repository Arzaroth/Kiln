# DEC-20270102-af2528 Managed tool router

**Kind** Rule

**Status** active

**Who** The user asked Kiln to install the Ajax router instead of leaving it external. The agent chose the placement, on-demand process and trial.

**When** 2027-01-02

**What** Kiln installs the router from a pinned commit of the Jeff server, its lock file, and a base model and two adapters with fixed digests. It requires an NVIDIA GPU with 2.6 GB free and asks for one decision before it reports success. The Odysseus link starts the router on a private socket at the first decision and stops it after ten idle minutes, in gaming mode, when it is removed or with the link. A pause or removal ends requests that are waiting, starting or running. An installed router stays listed without a visible GPU, so it can always be removed. Models whose name starts with Ajax use it without configuration. A router in `models.json` takes priority, and an entry without a port selects the installed one.

**Why** Ajax was trained with this router, and setting it up by hand takes a clone, a Python environment, three downloads and a background server. This refines [DEC-20270101-cd8fe0](DEC-20270101-cd8fe0-agent-runtime.md), which left the router external because it might not fit in memory. The review shows the cost, and the process holds memory only during a chat. Odysseus waits 30 seconds for a decision, while the first one here took 32 because it compiled GPU code. The trial does that once. A socket in a private folder needs no port and no second key.

**Where** `crates/kiln-core/src/studio/router.rs` installs, tries and runs the router. `crates/kiln-core/src/studio/front.rs#tool_router` selects it and `crates/kiln-core/src/resident.rs` runs processes on demand, including the embedding model in `crates/kiln-core/src/gateway/abilities.rs`. `crates/kiln-core/src/studio/abilities.rs` and `crates/kiln-core/src/studio/abilities.json` hold the files. `crates/kiln-core/src/studio.rs`, `crates/kiln-core/src/lib.rs`, `Studio.qml#routeTitle`, `i18n/en.json` and `i18n/fr.json` connect it to Launcher.

**Tests** `crates/kiln-core/src/resident.rs#a_pause_rejects_starting_and_queued_requests` covers a pause during a start and `crates/kiln-core/src/resident.rs#a_pause_ends_a_stalled_request` one during a decision. `tests/test_studio.py` covers selection, priority, the link, gaming mode and removal while it runs. `tests/test_abilities.py` covers the GPU checks, a changed source and a failed trial. `tests/qml/drive.qml` covers when Launcher offers it.

**Evidence** User request in the Kiln session on 2027-01-02. [Odysseus setup script](https://github.com/odysseus-dev/odysseus/blob/8e97f29f4600b9afe2defb58997a1b0e8db0b36a/scripts/ajax_router_server.py) names the same commits. On an RTX 4080 SUPER the same day, a start with compiled code answered after 8 to 10 seconds, later decisions took 50 ms and the process held 2.1 to 2.4 GB of GPU memory.

**Revisit** Update the pins when Odysseus changes them. Offer AMD cards when the lock file supports them.
