# Runtime

The manifest loads Widget.qml on demand. A bar press or IPC toggle opens a KeyboardPanel containing Manager.qml. The manager keeps selection by model ID across list updates. The engine owns queries, the single command in flight and any outstanding confirmation.

Opening triggers list and status reads. Active models trigger a separate memory query. An eight-second timer updates status and host memory while open. The watched engine file supplies intermediate progress. Overlapping reads of the same kind schedule one follow-up read.

Models.js validates snapshots, builds rows and converts allowed actions to argument arrays. Confirming looks up the original ID again and checks the DNS target. The command builder checks the action again. A new keyboard selection cannot redirect an earlier confirmation.

## Sources

[Manifest](../../manifest.json), [widget](../../Widget.qml), [panel](../../Manager.qml), [engine](../../Engine.qml), [model logic](../../Models.js)
