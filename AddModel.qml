pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as Controls
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

Item {
    id: root
    required property Engine backend
    required property Commons.Translations labels
    signal leave()
    property var engines: []
    property string runtime: engines[0] || ""
    property string source: "ollama"
    property int contextSize: 8192
    property bool webui: false
    property string name: ""
    property string variant: ""
    property var results: []
    property var review: null
    property string page: "search"
    property string operation: ""
    property string failure: ""
    property var progress: null
    property bool canceling: false
    property bool confirming: false
    property var contexts: []
    property bool prompting: false
    readonly property bool direct: contexts.length > 0
    readonly property bool local: source === "gguf" || source === "file"
    readonly property bool strata: runtime === "strata"
    readonly property bool managed: runtime.startsWith("kiln-")
    readonly property string warning: strata ? "replaceWarning" : managed ? "managedWarning" : "tagWarning"
    readonly property bool busy: lookup.running || install.running
    readonly property color ink: Commons.Color.popups.text
    readonly property color accent: Commons.Color.accent
    readonly property real fraction: progress && progress.total > 0 ? Math.min(1, progress.completed / progress.total) : 0
    implicitHeight: list.visible ? Style.space(480) : ["progress", "done", "failed"].includes(page) ? layout.implicitHeight
        : Math.max(Style.space(270), layout.implicitHeight)

    function t(key) { return labels.t(key) }
    function title(engine) { return ({"kiln-basalt":"Basalt", "kiln-llama":"llama.cpp"})[engine] || engine }
    function gib(n) { return Number.isFinite(n) ? Commons.I18n.formatNumber(n, 1) + " GiB" : "?" }
    function request() {
        return {runtime: runtime, source: strata ? "strata" : managed ? "hf" : source, context: contextSize,
                name: local ? tag.text.trim() : name, variant: variant, webui: webui,
                query: local ? "" : field.text.trim(), path: local ? field.text.trim() : ""}
    }
    function start() {
        if (direct) contextSize = 8192
        contexts = []
        reset()
        query("engines")
    }
    function load(row) {
        choose("strata", "ollama")
        name = row.family
        variant = row.variant
        contexts = row.contexts
        contextSize = row.context
        page = "review"
        prompting = true
        query("preview")
    }
    function resize(size) {
        contextSize = size
        review = null
        query("preview")
    }
    function choose(engine, catalog) {
        runtime = engine
        source = catalog
        webui = false
        field.clear()
        tag.clear()
        reset()
    }
    function reset() {
        page = "search"
        results = []
        review = null
        failure = ""
        name = ""
        variant = ""
    }
    function back() {
        if (busy) return
        if (direct || page === "search" || page === "done") leave()
        else if (page === "review" && !local) {
            page = "variants"
            failure = ""
        } else if (page === "variants") query("search")
        else reset()
    }
    function pick(value) {
        if (page === "results") {
            name = value
            query("variants")
        } else {
            variant = value
            query("preview")
        }
    }
    function query(action) {
        if (busy) return
        failure = ""
        operation = action
        lookup.command = ["timeout", "45", backend.cli, "catalog", action, "--data", JSON.stringify(request())]
        lookup.running = true
    }
    function receive(data) {
        if (operation === "engines") {
            engines = data
            choose(engines[0] || "", "ollama")
            field.forceActiveFocus()
        } else if (operation === "preview") {
            review = data
            page = "review"
            confirming = prompting && backend.opened && review.verdict !== "diskLow"
            prompting = false
        } else {
            page = operation === "search" ? "results" : "variants"
            results = data
            list.currentIndex = 0
            list.positionViewAtBeginning()
            list.forceActiveFocus()
        }
    }
    function apply() {
        confirming = false
        if (!backend.opened || busy || !review || review.verdict === "diskLow") return
        const data = request()
        data.token = review.token
        failure = ""
        canceling = false
        progress = null
        install.command = [backend.cli, "catalog", "install", "--data", JSON.stringify(data)]
        install.running = true
        page = "progress"
    }
    function cancel() {
        canceling = true
        install["signal"](15)
    }

    Process {
        id: lookup
        objectName: "catalog"
        stdout: StdioCollector { id: reply; waitForEnd: true }
        stderr: StdioCollector { id: issue; waitForEnd: true }
        onExited: function(code, status) {
            if (code || status) root.failure = issue.text.trim().slice(0, 220) || root.t("catalogFailed")
            else {
                try { root.receive(JSON.parse(reply.text)) }
                catch (error) { root.failure = root.t("catalogFailed") }
            }
        }
    }
    Process {
        id: install
        objectName: "transfer"
        stdout: SplitParser {
            onRead: function(line) {
                try { root.progress = JSON.parse(line) }
                catch (error) { root.progress = null }
            }
        }
        stderr: StdioCollector { id: problem; waitForEnd: true }
        onExited: function(code, status) {
            root.failure = code || status ? (problem.text.trim().slice(0, 220) || root.t("catalogFailed")) : ""
            root.page = root.failure ? "failed" : "done"
            root.backend.selectPage("models")
            root.backend.refresh()
        }
    }

    component Label: Text {
        textFormat: Text.PlainText
        color: root.ink
        font.family: Style.font.family
        font.pixelSize: Style.font.body
        wrapMode: Text.Wrap
        Layout.fillWidth: true
    }
    component Action: Button {
        foreground: root.ink
        focusable: true
        horizontalPadding: Style.space(8)
        verticalPadding: Style.space(7)
        opacity: enabled ? 1 : 0.5
    }
    component Field: TextInput {
        id: editor
        required property string hint
        Layout.fillWidth: true
        color: root.ink
        selectionColor: root.accent
        font.family: Style.font.family
        font.pixelSize: Style.font.body
        padding: Style.space(9)
        maximumLength: 1024
        clip: true
        selectByMouse: true
        activeFocusOnTab: true
        Rectangle {
            anchors.fill: parent
            z: -1
            color: Util.alpha(root.ink, 0.06)
            border.color: editor.activeFocus ? root.accent : Util.alpha(root.ink, 0.2)
            Label {
                anchors.fill: parent
                anchors.margins: Style.space(9)
                visible: !editor.text
                text: editor.hint
                color: Util.alpha(root.ink, 0.7)
            }
        }
    }

    Keys.onEscapePressed: back()
    ColumnLayout {
        id: layout
        anchors.fill: parent
        spacing: Style.space(12)
        RowLayout {
            Action {
                text: "‹ " + root.t("back")
                enabled: !root.busy
                onClicked: root.back()
            }
            Label {
                font.pixelSize: Style.font.heading
                font.bold: true
                horizontalAlignment: Text.AlignRight
                text: root.t(root.direct ? "replace" : "addModel")
            }
        }
        ColumnLayout {
            visible: root.page === "search" && root.engines.length > 0
            enabled: !root.busy
            Layout.fillWidth: true
            spacing: Style.space(10)
            RowLayout {
                Label { text: root.t("runtime") }
                Action {
                    text: root.title(root.runtime) + (root.engines.length > 1 ? "  ›" : "")
                    selected: true
                    onClicked: root.choose(root.engines[(root.engines.indexOf(root.runtime) + 1) % root.engines.length], "ollama")
                }
            }
            RowLayout {
                visible: !root.strata && !root.managed
                Repeater {
                    model: ["ollama", "hf", "gguf", "file"]
                    Action {
                        required property string modelData
                        Layout.fillWidth: true
                        text: ({ollama:"Ollama", hf:"Hugging Face", gguf:"GGUF", file:"Modelfile"})[modelData]
                        selected: root.source === modelData
                        onClicked: root.choose(root.runtime, modelData)
                    }
                }
            }
            Label {
                font.pixelSize: Style.font.bodySmall
                text: root.t(root.strata ? "strataHint" : root.managed ? "managedHint" : root.local ? root.source === "gguf" ? "ggufHint" : "fileHint" : "searchHint")
            }
            Field {
                id: field
                objectName: "searchField"
                hint: root.t(root.local ? "absolutePath" : "findModel")
                onAccepted: if (!root.local) root.query("search")
            }
            Field {
                id: tag
                objectName: "modelTag"
                visible: root.local
                hint: root.t("newTag")
            }
            RowLayout {
                Label { text: root.t(root.strata ? "contextSetting" : "contextEstimate") }
                Action {
                    text: "−"
                    enabled: root.contextSize > 2048
                    onClicked: root.contextSize /= 2
                }
                Label {
                    Layout.fillWidth: false
                    text: root.contextSize / 1024 + "K"
                    font.bold: true
                }
                Action {
                    text: "+"
                    enabled: root.contextSize < 1048576
                    onClicked: root.contextSize *= 2
                }
            }
            Action {
                visible: ["ollama", "strata"].includes(root.runtime)
                text: (root.webui ? "☑ " : "☐ ") + root.t("addRoute")
                selected: root.webui
                onClicked: root.webui = !root.webui
            }
            Label {
                visible: root.webui
                text: root.t("routeWarning")
                font.pixelSize: Style.font.bodySmall
            }
            Action {
                Layout.fillWidth: true
                text: root.t(root.local ? "preview" : "search")
                selected: true
                enabled: !root.local || !!(field.text.trim() && tag.text.trim())
                onClicked: root.query(root.local ? "preview" : "search")
            }
        }
        Label {
            visible: root.page === "search" && !root.engines.length && !root.busy && !root.failure
            text: root.t("noEngines")
        }
        Label {
            visible: list.visible
            text: root.t(root.page === "variants" ? "variants" : "results") + " · " +
                  (root.page === "variants" ? root.name : field.text) + " (" + root.results.length + ")"
            font.bold: true
        }
        ListView {
            id: list
            visible: root.page === "results" || root.page === "variants"
            enabled: !root.busy
            Layout.fillHeight: true
            Layout.fillWidth: true
            model: root.results
            clip: true
            spacing: Style.space(4)
            Controls.ScrollBar.vertical: Controls.ScrollBar {}
            Keys.onReturnPressed: if (currentIndex >= 0 && count) root.pick(root.results[currentIndex])
            delegate: Action {
                required property int index
                required property string modelData
                width: list.width - Style.space(10)
                text: modelData
                selected: list.currentIndex === index
                onClicked: root.pick(modelData)
            }
            Label { anchors.centerIn: parent; visible: !list.count; text: root.t("noResults") }
        }
        Label {
            visible: !!root.review && !list.visible
            text: root.review ? root.title(root.runtime) + " / " + root.review.model : ""
            font.bold: true
        }
        ColumnLayout {
            visible: root.page === "review"
            Layout.fillWidth: true
            spacing: Style.space(10)
            RowLayout {
                visible: root.direct
                enabled: !root.busy
                readonly property int step: root.contexts.indexOf(root.contextSize)
                Label { text: root.t("contextSetting") }
                Action {
                    objectName: "smaller"
                    text: "−"
                    enabled: parent.step > 0
                    onClicked: root.resize(root.contexts[parent.step - 1])
                }
                Label {
                    Layout.fillWidth: false
                    text: root.contextSize / 1024 + "K"
                    font.bold: true
                }
                Action {
                    objectName: "larger"
                    text: "+"
                    enabled: parent.step < root.contexts.length - 1
                    onClicked: root.resize(root.contexts[parent.step + 1])
                }
            }
            Label {
                color: root.review && ["diskLow", "memoryLow", "contextHigh"].includes(root.review.verdict) ? Commons.Color.urgent : root.accent
                text: root.review ? root.t(root.review.verdict) : ""
                font.bold: true
            }
            Label {
                text: {
                    const r = root.review
                    if (!r) return ""
                    const lines = [
                        root.t("memoryNeed") + "  " + root.gib(r.need) + " · " + root.contextSize / 1024 + "K",
                        root.t("kvCache") + "  " + root.gib(r.cache) + (r.heuristic ? " *" : ""),
                        root.t(r.diskUpperBound ? "diskMax" : "diskNeed") + "  " + root.gib(r.disk) + " / " + root.gib(r.free.disk),
                        root.t("freeMemory") + "  " + root.gib(r.free.ram) + " RAM · " + root.gib(r.free.gpu) + " VRAM"
                    ]
                    if (r.diskUpperBound && Number.isFinite(r.free.disk) && r.free.disk < r.disk + 0.5) lines.push(root.t("diskWarning"))
                    if (r.limit) lines.push(root.t("contextLimit") + "  " + r.limit)
                    if (r.damaged && r.damaged.length) lines.push(root.t("damagedFiles") + "  " + r.damaged.join(", "))
                    if (r.reused) lines.push(root.t("reused") + "  " + root.gib(r.reused))
                    if (r.fit) lines.push(root.t("placement") + "  " + root.t("studio.fit." + r.fit))
                    if (r.parts && r.parts.length) lines.push(root.t("includes") + "  " + r.parts.map(p => root.t("part." + p)).join(", "))
                    if (r.similar) lines.push(root.t("similar").arg(r.similar.name).arg(r.similar.rate.toFixed(1)))
                    if (r.quant) lines.push(root.t("quant") + "  " + r.quant)
                    if (r.base) lines.push("FROM " + r.base)
                    if (r.heuristic) lines.push(root.t("roughCache"))
                    return lines.join("\n")
                }
            }
            Label { text: root.t(root.warning) }
            Action {
                Layout.fillWidth: true
                text: root.t(root.strata ? "replace" : "install")
                selected: true
                enabled: !!root.review && root.review.verdict !== "diskLow" && !root.busy
                onClicked: root.confirming = true
            }
        }
        Label {
            visible: !!root.review && !!root.review.alias && !list.visible
            text: visible ? "Open WebUI · " + root.review.alias : ""
        }
        Label {
            visible: root.busy || root.page === "done"
            text: lookup.running ? root.t("checking") : root.t(root.page === "done" ? "complete"
                : root.canceling ? "canceling" : root.progress ? root.progress.stage : "checking")
                + (root.fraction && install.running ? " · " + Math.floor(root.fraction * 100) + "%" : "")
        }
        ProgressTrack {
            opened: root.backend.opened
            fraction: root.fraction
            visible: root.page === "progress"
        }
        Label { visible: !!root.failure; text: root.failure; color: Commons.Color.urgent; maximumLineCount: 4; elide: Text.ElideRight }
        Item { Layout.fillHeight: true; visible: !list.visible }
        Action {
            visible: root.page === "progress"
            enabled: !root.canceling && (!root.progress || !["creating", "restoring"].includes(root.progress.stage))
            text: root.t("cancel")
            onClicked: root.cancel()
        }
        Action {
            visible: !!root.failure
            text: root.t("retry")
            onClicked: root.query(root.operation)
        }
        Action {
            visible: root.page === "done"
            text: root.t("models")
            selected: true
            onClicked: root.leave()
        }
    }
    ConfirmDialog {
        id: confirm
        anchors.fill: parent
        opened: root.confirming
        selectedIndex: 0
        message: !root.review ? "" : root.review.model
                 + (root.strata ? " · " + root.contextSize / 1024 + "K\n" + root.t("memoryNeed") + "  " + root.gib(root.review.need) : "")
                 + "\n" + root.t(root.warning)
                 + (root.webui ? "\n" + root.t("routeWarning") : "")
        cancelText: root.t("cancel")
        confirmText: root.t(root.strata ? "replaceShort" : "install")
        onOpenedChanged: {
            selectedIndex = 0
            if (opened) forceActiveFocus()
            else root.forceActiveFocus()
        }
        Keys.onPressed: function(event) { handleKey(event); event.accepted = true }
        onCanceled: root.confirming = false
        onConfirmed: root.apply()
    }
}
