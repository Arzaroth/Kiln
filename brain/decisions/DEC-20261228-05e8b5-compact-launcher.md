# DEC-20261228-05e8b5 Compact launcher

**Kind** ADR

**Status** active

**Who** The user requested engine, model and frontend selection, separate handling of dependencies, managed setup and speed comparisons in the bar. The agent chose the private relay, GPU mapping and measurement protocol.

**When** 2026-12-28

**What** Keep the launcher and comparisons in one compact popup. Keep manual servers under operator control. Offer pinned Basalt builds and model packs under Kiln's private directory, user units for inference and a dedicated Compose project for each optional chat app. Recompute the reviewed plan on apply. Keep the existing Omarchy, coding session and shared gateway contracts. Pin the systemd unit identity and credential fingerprint independently so older registrations remain readable without mutation.

**Why** Selecting a model for a client must preserve its runtime identity. A container cannot use the workstation's loopback address directly. A Unix socket can expose the two operations a chat frontend needs without binding an inference port to the LAN. The benchmark uses reported token counts and observed stream timings so operators can compare settings on their own machines.

**Where** `Studio.qml` `Manager.qml` `Engine.qml` `Models.js` `qmldir` `i18n/en.json` `i18n/fr.json` `crates/kiln/src/main.rs` `crates/kiln-core/src/lib.rs` `crates/kiln-core/src/studio.rs` `crates/kiln-core/src/studio/assets.json` `crates/kiln-core/src/studio/bench.rs` `crates/kiln-core/src/studio/front.rs` `crates/kiln-core/src/clients.rs` `crates/kiln-core/src/services.rs` `crates/kiln-core/src/runtime.rs` `crates/kiln-core/src/wire.rs` `brain/impact.json` `.impeccable/design.json`

**Tests** `tests/test_studio.py` simulates release verification, GPU selection, local serving, synthetic measurements, frontend projects and authenticated requests. `tests/qml/drive.qml` and `tests/qml/run.sh` exercise the selection and review flows offscreen. `.repo/scenario.py` includes launcher-only changes in the Qt comparison.

**Evidence** The user explicitly chose the compact bar. The [Basalt installation guide](https://github.com/jesdga95/basalt/blob/main/docs/install.md) describes the release layout and Python environment. The release archives were checked for the executable and lockfile. Qt captures used simulated services. On 2026-12-28 the agent reproduced the Qt 6.10.2 parser failure from PR 25 on fbc4919. The long preset retains its key and uses a separate contextLimit variable. The agent reproduced all seven first-round review findings on that head with temporary homes. Managed clients must expire on restart, launch must verify readiness, failed or interrupted trials must stop, partial streams cannot score, reinstall must recheck the pack and failed frontend changes must be recoverable. On the same date the agent reproduced the follow-up upgrade failure by starting a simulated unit with the earlier build and discovering it with fa49016. Older unit IDs were random and cannot be inferred from the API key.

**Revisit** Recheck the pins, GPU compatibility, frontend environment variables and measurement protocol when releases or supported platforms change.

**Alternatives** A separate setup window conflicts with the user's workflow. Using host networking would expose unrelated local services to a frontend. Routing through a shared alias can change the selected provider.

**Consequences** The launcher requires a recent CLI. Managed Basalt needs NVIDIA GPU 0 and user systemd on Linux x86-64. Optional web apps require local Docker Compose and occupy separate storage. Disconnect preserves their data. A stopped service may require a new launch after login. Automatic comparisons consume GPU time and cannot measure answer quality.
