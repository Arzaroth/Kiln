# Runtime

The [Rust CLI](../../crates/kiln/src/main.rs) maps commands to [kiln-core](../../crates/kiln-core/src/lib.rs). The core handles deployments, runtime discovery, streaming and per-client sessions. The CLI owns [Selvedge integration](../../crates/kiln/src/project.rs). It runs synchronous release operations outside the async runtime.

The manifest loads Widget.qml on demand. A bar press or IPC toggle opens a KeyboardPanel containing Manager.qml. The manager keeps selection by model ID across list updates. The engine owns queries, the single command in flight and any outstanding confirmation.

Kiln also requests `~/.local/bin/kiln list --json` on open and while visible. A missing CLI leaves native views available. Models.js validates the response, keeps model and service actions separate and limits provider targets to runtime IDs. The panel only offers managed memory and removal actions that the CLI advertises for the current model state and the runtime supports. Load, Unload and Remove appear at the right edge of eligible rows. The keyboard cursor moves through the row icons and the remaining actions below the list. Strata can load and unload, while Ollama also supports tag removal. Engine.qml cancels a stale service confirmation on identity mismatch. The CLI verifies the container ID again before sending a command.

Run is the first action on managed models, running native recipes and running paired peers. The engine resolves the [harness](../features/runtimes.md#clients) and model ID at activation. For a row offering Load it holds the launch arguments until that job succeeds. Moving the selection cannot redirect the launch. Closing the panel discards those arguments even if the user reopens it before the load finishes.

The header reads the manifest beside Engine.qml. The `arzaroth.kiln.info` IPC target exposes `status` for the widget version, loading flag, current row count and inventory counts. Model and service counts are null until a CLI snapshot is available. The `refresh` method requests one snapshot without opening the panel or starting periodic polling.

The **Updates** button, the version and **u** trigger an explicit release check. A cached offer immediately shows a banner with **Update Kiln** or the installation owner’s instructions. The banner button rechecks the release before asking for confirmation. A confirmation binds to the displayed release. A changed version or external owner prevents the widget from launching the updater. See [distribution](distribution.md).

Hovering over the bar icon while closed requests one CLI inventory and native status snapshot. Active native models trigger a memory read. The widget updates the shell tooltip only while the pointer remains over the icon. It requests the native catalog only if the active model lacks a memory type in both status and cached recipes. Hover skips tailnet discovery and starts no polling timer. See [model memory](../features/runtimes.md#model-memory) for the calculation.

Opening triggers list and status reads. Active models trigger a separate memory query. An eight-second timer updates status and host memory while open. The watched engine file supplies intermediate progress. Overlapping reads of the same kind schedule one follow-up read.

Models.js validates snapshots, builds rows and converts allowed actions to argument arrays. Confirming looks up the original ID again and checks the DNS target. The command builder checks the action again. A new keyboard selection cannot redirect an earlier confirmation.

[AddService.qml](../../AddService.qml) reads `kiln services list` on demand. The CLI returns service availability, device access, template choices and a snapshot token. The panel binds the token and selected settings to the confirmation. The [service installer](../../crates/kiln-core/src/services.rs) acquires the same lock as model installs, rebuilds the catalog and rejects stale choices. It pins Docker commands to the inspected Unix socket through the final health poll. It checks the Docker daemon, resolved configuration, router identity and target absence before each pull and start. Progress events identify the service and stage. Closing the panel clears an unconfirmed request and lets a confirmed job finish.

[ImageUpdates.qml](../../ImageUpdates.qml) opens from a service row. The CLI includes cached image checks, skip settings and recovery targets in the `images` field of `list --json`. A due daily check starts only from an open panel and waits for image confirmations to close. Versions keep their selection by tag. Registry queries never pull images. The [image updater](../../crates/kiln-core/src/services/images.rs) serializes mutations, revalidates the selected version and deployment and binds rollback to the old local image ID. It records the pending replacement before calling Compose, verifies the stopped container and starts it by ID. A later rollback can reconcile interrupted discovery against the recorded deployment and image IDs. See [image updates](../features/images.md).

**Update all** binds the ordered list of service names, containers, current images, proposed tags and tokens to one confirmation. The CLI rebuilds this list under the install lock and verifies each target before the first pull. Each successful Compose edit refreshes the tokens for unchanged services. The same lock covers every pull, recreation and health check in the batch.

[AddModel.qml](../../AddModel.qml) owns explicit catalog queries, install confirmation and progress. The shell retains that content across panel closes. The [CLI](../../crates/kiln-core/src/acquire.rs) serializes catalog installs under a file lock, rechecks the preview and streams JSON progress. The [transport](../../crates/kiln-core/helpers/wire.py) watches the installer's input pipe for cancellation during a pull. [Deployment changes](../../crates/kiln-core/src/reconfigure.rs) check the service identity and file contents before replacement.

## Sources

[Manifest](../../manifest.json), [widget](../../Widget.qml), [panel](../../Manager.qml), [engine](../../Engine.qml), [model logic](../../Models.js)
