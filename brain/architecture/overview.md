# Runtime

The manifest loads Widget.qml on demand. A bar press or IPC toggle opens a KeyboardPanel containing Manager.qml. The manager keeps selection by model ID across list updates. The engine owns queries, the single command in flight and any outstanding confirmation.

Kiln also requests `~/.local/bin/kiln list --json` on open and while visible. A missing CLI leaves native views available. Models.js validates the response, keeps model and service actions separate and limits provider targets to runtime IDs. The panel only offers managed memory and removal actions that the CLI advertises for the current model state and the runtime supports. Strata can load and unload, while Ollama also supports tag removal. Engine.qml cancels a stale service confirmation on identity mismatch. The CLI verifies the container ID again before sending a command.

The header reads the manifest beside Engine.qml. The `arzaroth.local-models.info` IPC target exposes `status` for the widget version, loading flag, current row count and inventory counts. Model and service counts are null until a CLI snapshot is available. The `refresh` method requests one snapshot without opening the panel or starting periodic polling.

Opening triggers list and status reads. Active models trigger a separate memory query. An eight-second timer updates status and host memory while open. The watched engine file supplies intermediate progress. Overlapping reads of the same kind schedule one follow-up read.

Models.js validates snapshots, builds rows and converts allowed actions to argument arrays. Confirming looks up the original ID again and checks the DNS target. The command builder checks the action again. A new keyboard selection cannot redirect an earlier confirmation.

## Sources

[Manifest](../../manifest.json), [widget](../../Widget.qml), [panel](../../Manager.qml), [engine](../../Engine.qml), [model logic](../../Models.js)
