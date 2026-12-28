import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import "Models.js" as Models

Item {
    id: root
    visible: false
    property string version: ""
    property bool opened: false
    property bool sharing: false
    property string home: Quickshell.env("HOME")
    property var status: null
    property var recipes: []
    readonly property string cli: home + "/.local/bin/kiln"
    readonly property string preferredHarness: preference.text().trim() === "pi" ? "pi" : "opencode"
    readonly property string harness: stack ? preferredHarness : "pi"
    property bool saveFailed: false
    property var stack: null
    property var images: null
    property var downloads: []
    property string downloadsFor: ""
    readonly property var services: stack ? Models.imageRows(stack.services, images) : []
    readonly property bool imageChecking: imageCheck.running
    property double imageAttempt: 0
    property bool imageConfirming: false
    readonly property string imageProblem: imageCheck.problem
    property bool checked: false
    readonly property var release: stack && stack.update ? stack.update : null
    property string page: "models"
    readonly property bool hasCli: !!stack || !!deployment.problem
    readonly property bool managed: !!stack && !!(stack.models.length || services.length || stack.errors)
    readonly property bool servicesPage: managed && !sharing && page === "services"
    readonly property bool modelsPage: managed && !sharing && page === "models"
    property var memory: ({})
    property var network: null
    property var free: null
    property string failure: ""
    property string pending: ""
    property string target: ""
    property var confirmation: null
    readonly property bool loading: deployment.running || listing.running || snapshot.running || (sharing && survey.running)
    readonly property bool sampling: deployment.running || snapshot.running || usage.running || listing.running
    readonly property var modelMemory: Models.modelMemory(stack, status, memory, recipes)
    readonly property string problem: failure || (servicesPage && imageProblem) || (modelsPage && downloaded.problem) || (sharing ? survey.problem
        : deployment.problem || (servicesPage || modelsPage ? "" : snapshot.problem || listing.problem || usage.problem))
    readonly property string pin: agent.text.trim() === "local" && status
        ? (selected.text.trim().includes("/") || status.models[selected.text.trim()]
            ? selected.text.trim() : status.last || "") : ""
    readonly property var rows: {
        if (servicesPage) return services
        if (modelsPage) return Models.withDownloads(stack.models, downloads)
        return Models.inventory(recipes, status, network, memory, free, pin, sharing)
    }

    FileView {
        id: preference
        path: root.home + "/.config/kiln/harness"
        printErrors: false
        blockAllReads: true
        blockWrites: true
        onSaveFailed: root.saveFailed = true
    }

    function saveHarness(name) {
        if (name !== "opencode" && name !== "pi") return
        saveFailed = false
        preference.setText(name + "\n")
    }

    function selectPage(name) {
        confirmation = null
        page = name
        sharing = name === "network"
    }

    function nextPage(direction) {
        const pages = managed ? ["models", "services", "native", "network"] : ["native", "network"]
        const index = pages.indexOf(sharing ? "network" : managed ? page : "native")
        selectPage(pages[(index + direction + pages.length) % pages.length])
    }

    FileView {
        path: Qt.resolvedUrl("manifest.json")
        onLoaded: {
            const manifest = JSON.parse(text())
            root.version = manifest.version
            if (manifest.id === "arzaroth.local-models") {
                const script = Qt.resolvedUrl("../.kiln-migrate.sh").toString()
                Quickshell.execDetached(["bash", decodeURIComponent(script.slice("file://".length)), "--migrate-widget"])
            }
        }
    }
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
            problem = data || (kind === "stack" && code === 127) ? "" : (["stack", "release", "images", "downloads"].includes(kind) ? "Kiln" : "omarchy models " + kind) + " · " + (Models.clean(errors.text, 240) || (code ? "exit " + code : "invalid JSON"))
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
            const active = value ? Object.values(value.models).filter(m => m.unit === "active" && m.kind === "text") : []
            if (active.length) {
                if (!root.opened && !listing.running && active.some(m =>
                    !Models.memoryKind(m, root.recipes.find(r => r.id === m.recipe)))) listing.read()
                usage.read()
            } else root.memory = ({})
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

    Query {
        id: deployment
        kind: "stack"
        command: ["timeout", "30", root.cli, "list", "--json"]
        onReceived: function(value) {
            root.stack = value
            if (!imageCheck.running && value) root.images = value.images
            root.findDownloads()
            if (root.opened && root.images && root.images.daily && root.images.due && root.services.length
                && Date.now() - root.imageAttempt > 3600000) root.checkImages()
        }
    }

    Query {
        id: downloaded
        kind: "downloads"
        command: ["timeout", "45", root.cli, "catalog", "installed", "--data", '{"runtime":"strata"}']
        onReceived: value => root.downloads = value || []
    }

    function findDownloads() {
        if (!opened || !stack) return
        const service = stack.services.find(s => s.service === "strata")
        const model = stack.models.find(m => m.runtime === "strata")
        const key = service && model ? service.identity + "/" + model.id : ""
        if (!key || key === downloadsFor) return
        downloadsFor = key
        downloaded.read()
    }

    Query {
        id: imageCheck
        kind: "images"
        command: ["timeout", "180", root.cli, "images", "check"]
        onReceived: function(value) {
            if (value) root.images = value
        }
    }

    function checkImages() {
        if (!opened || imageChecking || pending || confirmation || imageConfirming) return
        imageCheck.problem = ""
        imageAttempt = Date.now()
        imageCheck.read()
    }

    function imagePreference(operation, extra) {
        if (!opened || imageChecking || pending || confirmation) return
        failure = ""
        startJob("imageSettings", "Kiln", [cli, "images", operation].concat(extra || []))
    }

    Query {
        id: updates
        kind: "release"
        command: ["timeout", "45", root.cli, "--check-update"]
        onReceived: function(value) {
            root.pending = ""
            root.target = ""
            root.failure = problem
            if (!value || !root.opened || !root.stack) return
            root.stack = Object.assign({}, root.stack, {update: value})
            root.checked = true
            if (value.available && !value.owner)
                root.confirmation = {action: "upgrade", version: value.latest}
        }
    }

    function checkRelease() {
        if (!opened || pending || confirmation || !release) return
        failure = ""
        checked = false
        pending = "check"
        target = "Kiln"
        updates.read()
    }

    function sampleMemory() {
        if (opened || sampling) return
        deployment.read()
        snapshot.read()
    }

    function refresh() {
        downloadsFor = ""
        deployment.read()
        ram.reload()
        agent.reread()
        selected.reread()
        listing.read()
        snapshot.read()
        if (sharing) survey.read()
    }

    onOpenedChanged: {
        checked = false
        confirmation = null
        if (opened) refresh()
        else {
            job.afterLoad = null
            selectPage("models")
        }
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
            if (!deployment.running && root.stack) deployment.read()
            if (!snapshot.running) snapshot.read()
        }
    }

    function request(id, action) {
        if (!opened || pending || confirmation) return
        const row = rows.find(item => item.id === id)
        if (!Models.managedCommand(row, action, cli, harness).length) return
        if (["setup", "remove", "update", "share", "pair", "stopService"].includes(action)) {
            confirmation = { row: row, action: action, identity: row.identity, dns: row.dns }
        } else run(row, action)
    }

    function confirm() {
        const choice = confirmation
        confirmation = null
        if (!choice || !opened || pending) return
        if (choice.action === "upgrade") {
            if (release && release.available && !release.owner && release.latest === choice.version) {
                checked = false
                startJob("upgrade", "Kiln", [cli, "--update"])
            }
            return
        }
        const row = rows.find(item => item.id === choice.row.id)
        if (row && row.dns === choice.dns && row.identity === choice.identity) run(row, choice.action)
    }

    function launch(id, client) {
        if (opened && !pending && !confirmation && stack)
            run(stack.models.find(item => item.id === id), "launch", client)
    }

    function run(row, action, client = harness) {
        const argv = Models.managedCommand(row, action, cli, client)
        if (!argv.length) return
        failure = ""
        if (action === "launch" && row.actions.includes("load")) {
            job.afterLoad = argv
            startJob("load", row.id, Models.managedCommand(row, "load", cli))
            return
        }
        if (action === "launch" || action === "webui") {
            Util.execArgv(argv)
            closeRequested()
            return
        }
        startJob(action, row.id, argv)
    }

    function startJob(action, name, argv) {
        pending = action
        target = name
        job.command = argv
        job.running = true
    }

    signal closeRequested()

    Process {
        id: job
        stdout: SplitParser { onRead: line => job.note(line) }
        stderr: SplitParser { onRead: line => job.note(line) }
        property string lastLine: ""
        property var afterLoad: null
        function note(line) {
            if (line.trim()) lastLine = Models.clean(line, 300)
        }
        onExited: function(code, exitStatus) {
            const launch = afterLoad
            afterLoad = null
            if ((code !== 0 || exitStatus) && !(root.pending === "setup" && code === 126))
                root.failure = root.target + " · " + (lastLine || "exit " + code)
            lastLine = ""
            root.pending = ""
            root.target = ""
            if (launch && code === 0 && !exitStatus) {
                Util.execArgv(launch)
                root.closeRequested()
                return
            }
            progress.reload()
            root.refresh()
        }
    }
}
