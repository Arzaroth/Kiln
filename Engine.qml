import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import "Models.js" as Models

Item {
    id: root
    visible: false
    property bool opened: false
    property bool sharing: false
    property string home: Quickshell.env("HOME")
    property var status: null
    property var recipes: []
    property var memory: ({})
    property var network: null
    property var free: null
    property string failure: ""
    property string pending: ""
    property string target: ""
    property var confirmation: null
    readonly property bool loading: listing.running || snapshot.running || (sharing && survey.running)
    readonly property string problem: failure || snapshot.problem || (sharing ? survey.problem : listing.problem) || usage.problem
    readonly property string pin: agent.text.trim() === "local" && status
        ? (selected.text.trim().includes("/") || status.models[selected.text.trim()]
            ? selected.text.trim() : status.last || "") : ""
    readonly property var rows: Models.inventory(recipes, status, network, memory, free, pin, sharing)

    WatchedFile { id: agent; path: root.home + "/.config/omarchy/defaults/agent" }
    WatchedFile { id: selected; path: root.home + "/.config/omarchy/defaults/local-model" }
    FileView {
        id: ram
        path: "/proc/meminfo"
        printErrors: false
        onLoaded: root.free = Models.freeRam(text())
    }
    FileView {
        id: progress
        path: root.home + "/.local/state/omarchy/agent-local/status.json"
        watchChanges: root.opened
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            const data = Models.parse("status", text())
            if (data && root.opened) root.status = data
        }
    }

    component Query: Process {
        id: query
        required property string kind
        property string problem: ""
        property bool again: false
        signal received(var value)
        command: ["timeout", "30", "omarchy-models", kind, "--json"]
        stdout: StdioCollector { id: output; waitForEnd: true }
        stderr: StdioCollector { id: errors; waitForEnd: true }
        function read() {
            if (running) again = true
            else running = true
        }
        onExited: function(code, exitStatus) {
            const data = code === 0 && !exitStatus ? Models.parse(kind, output.text) : null
            problem = data ? "" : "omarchy models " + kind + " · " + (Models.clean(errors.text, 240) || (code ? "exit " + code : "invalid JSON"))
            received(data)
            if (again) {
                again = false
                Qt.callLater(query.read)
            }
        }
    }

    Query {
        id: listing
        kind: "list"
        onReceived: value => root.recipes = value || []
    }
    Query {
        id: snapshot
        kind: "status"
        onReceived: function(value) {
            root.status = value
            if (value && Object.keys(value.models).some(id => value.models[id].unit === "active"))
                usage.read()
            else root.memory = ({})
        }
    }
    Query {
        id: usage
        kind: "memory"
        onReceived: value => root.memory = value || {}
    }
    Query {
        id: survey
        kind: "network"
        onReceived: value => root.network = value
    }

    function refresh() {
        ram.reload()
        agent.reread()
        selected.reread()
        listing.read()
        snapshot.read()
        if (sharing) survey.read()
    }

    onOpenedChanged: {
        confirmation = null
        if (opened) refresh()
        else sharing = false
    }
    onSharingChanged: {
        confirmation = null
        network = null
        if (sharing && opened) survey.read()
    }
    Timer {
        running: root.opened
        interval: 8000
        repeat: true
        onTriggered: {
            ram.reload()
            if (!snapshot.running) snapshot.read()
        }
    }

    function request(id, action) {
        if (!opened || pending || confirmation) return
        const row = rows.find(item => item.id === id)
        if (!Models.command(row, action).length) return
        if (["setup", "remove", "update", "share", "pair"].includes(action)) {
            confirmation = { row: row, action: action }
        } else run(row, action)
    }

    function confirm() {
        const choice = confirmation
        confirmation = null
        if (!choice || !opened || pending) return
        const row = rows.find(item => item.id === choice.row.id)
        if (row && row.dns === choice.row.dns) run(row, choice.action)
    }

    function run(row, action) {
        const argv = Models.command(row, action)
        if (!argv.length) return
        failure = ""
        if (action === "launch") {
            Util.execArgv(argv)
            closeRequested()
            return
        }
        pending = action
        target = row.id
        job.command = argv
        job.running = true
    }

    signal closeRequested()

    Process {
        id: job
        stdout: SplitParser { onRead: line => job.note(line) }
        stderr: SplitParser { onRead: line => job.note(line) }
        property string lastLine: ""
        function note(line) {
            if (line.trim()) lastLine = Models.clean(line, 300)
        }
        onExited: function(code, exitStatus) {
            if ((code !== 0 || exitStatus) && !(root.pending === "setup" && code === 126))
                root.failure = root.target + " · " + (lastLine || "exit " + code)
            lastLine = ""
            root.pending = ""
            root.target = ""
            progress.reload()
            root.refresh()
        }
    }
}
