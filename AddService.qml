pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "Models.js" as Models

Item {
    id: root
    required property Engine backend
    required property Commons.Translations labels
    signal leave()
    property var catalog: null
    property int index: 0
    property bool nvidia: false
    property string context: "128k"
    readonly property var variants: catalog ? catalog.strata : []
    property int variantIndex: 0
    readonly property var variant: variants[variantIndex] || null
    property var confirmation: null
    property string failure: ""
    property var progress: null
    property bool finished: false
    readonly property var row: catalog ? catalog.rows[index] : null
    readonly property bool editable: !!row && !!catalog.settings && row.state === "available"
    readonly property var stages: ["configureService", "pullImage", "startContainer", "healthCheck", "healthy", "running"]
    readonly property bool busy: lookup.running || install.running
    readonly property bool choosing: !!row && !finished && !busy
    readonly property bool allowed: choosing && !catalog.problem && row.state === "available"
        && (!editable || row.id !== "strata" || !!variant)
        && (!editable || row.id !== "ollama" || !nvidia || catalog.nvidia)
        && (!editable || row.id !== "open-webui" || port.acceptableInput)
    readonly property color ink: Commons.Color.popups.text
    readonly property color accent: Commons.Color.accent
    readonly property color muted: Util.alpha(ink, 0.75)
    implicitHeight: Math.max(Style.space(260), layout.implicitHeight)

    function t(key) { return labels.t(key) }
    function start() {
        if (busy) return
        failure = ""
        progress = null
        confirmation = null
        finished = false
        catalog = null
        lookup.running = true
    }
    function back() {
        if (install.running) backend.closeRequested()
        else if (!busy) leave()
    }
    function select(i) {
        if (!choosing || confirmation) return
        index = i
        nvidia = !!catalog.settings && catalog.settings.nvidia
        context = catalog.settings ? catalog.settings.context : "128k"
        variantIndex = catalog.settings ? variants.findIndex(m => m.id === catalog.settings.model) : -1
        port.text = catalog.settings ? String(catalog.settings.port) : ""
    }
    function request() {
        const data = {service: row.id, token: catalog.token}
        if (editable) {
            if (row.id === "ollama") data.nvidia = nvidia
            if (row.id === "strata") {
                data.context = context
                data.model = variant.id
            }
            if (row.id === "open-webui") data.port = Number(port.text)
        }
        return JSON.stringify(data)
    }
    function review() {
        if (allowed && !backend.pending && backend.opened) confirmation = request()
    }
    function apply() {
        const data = confirmation
        confirmation = null
        if (!data || !allowed || !backend.opened || backend.pending || data !== request()) return
        backend.target = row.name
        backend.pending = "deploy"
        install.command = [backend.cli, "services", "install", "--data", data]
        install.running = true
    }
    function message() {
        if (!row) return ""
        const lines = [t("confirm.deploy").arg(row.name)]
        if (catalog.fresh) lines.push(t("initStack"))
        if (row.router) lines.push(t("includeRouter"))
        if (!catalog.settings) lines.push(t("customStack"))
        else if (row.id === "ollama") lines.push(nvidia ? "NVIDIA CDI" : "CPU")
        else if (row.id === "open-webui") lines.push("http://127.0.0.1:" + port.text)
        else if (row.id === "strata" && variant) {
            lines.push(variant.title, variant.id, t("contextSetting") + " · " + context)
            if (!catalog.fresh && variant.id !== catalog.settings.model) lines.push(t("keepRoutes"))
        }
        if (row.id === "strata") lines.push(t("strataDownload"))
        return lines.join("\n")
    }

    Process {
        id: lookup
        objectName: "serviceCatalog"
        command: ["timeout", "60", root.backend.cli, "services", "list"]
        stdout: StdioCollector { id: reply; waitForEnd: true }
        stderr: StdioCollector { id: issue; waitForEnd: true }
        onExited: function(code, status) {
            const data = code || status ? null : Models.parse("services", reply.text)
            if (!data) {
                root.failure = Models.clean(issue.text, 220) || root.t("catalogFailed")
                return
            }
            root.catalog = data
            const first = data.rows.findIndex(r => r.state === "available")
            root.select(Math.max(0, first))
        }
    }

    Process {
        id: install
        objectName: "serviceInstall"
        stdout: SplitParser {
            onRead: function(line) {
                try {
                    const data = JSON.parse(line)
                    const item = root.catalog.rows.find(r => r.id === data.service)
                    if (item && root.stages.includes(data.stage))
                        root.progress = {name: item.name, stage: data.stage}
                } catch (error) {}
            }
        }
        stderr: StdioCollector { id: problem; waitForEnd: true }
        onExited: function(code, status) {
            root.finished = true
            if (code || status) root.failure = Models.clean(problem.text, 220) || root.t("deployFailed")
            root.backend.pending = ""
            root.backend.target = ""
            root.backend.selectPage("services")
            root.backend.refresh()
        }
    }

    component Label: Text {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        color: root.ink
        font.family: Style.font.family
        font.pixelSize: Style.font.body
        wrapMode: Text.Wrap
    }

    component Action: Button {
        foreground: root.ink
        focusable: true
        horizontalPadding: Style.space(8)
        verticalPadding: Style.space(7)
        opacity: enabled ? 1 : 0.55
    }

    Keys.onEscapePressed: back()
    Keys.onUpPressed: select((index + 3) % 4)
    Keys.onDownPressed: select((index + 1) % 4)
    Keys.onReturnPressed: review()
    ColumnLayout {
        id: layout
        anchors.fill: parent
        spacing: Style.space(10)
        enabled: !root.confirmation
        RowLayout {
            Action {
                text: install.running ? root.t("hideService") : "‹ " + root.t("back")
                enabled: !lookup.running
                onClicked: root.back()
            }
            Label {
                text: root.t("addService")
                font.pixelSize: Style.font.heading
                font.bold: true
                horizontalAlignment: Text.AlignHCenter
            }
            Action {
                iconText: "󰑐"
                iconSpinning: root.busy
                enabled: !root.busy
                onClicked: root.start()
            }
        }
        ColumnLayout {
            visible: root.choosing
            Layout.fillWidth: true
            spacing: Style.space(9)
            Label {
                text: {
                    if (!root.catalog) return ""
                    const data = root.catalog
                    const info = [root.t("freeRam").arg(Commons.I18n.formatNumber(data.ram, 1))]
                    if (data.gpu !== null) info.push(root.t("freeVram").arg(Commons.I18n.formatNumber(data.gpu, 1)))
                    return info.join(" · ")
                }
                color: root.muted
            }
            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: Style.space(6)
                rowSpacing: Style.space(4)
                Repeater {
                    model: root.catalog ? root.catalog.rows : []
                    Action {
                        required property int index
                        required property var modelData
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        selected: root.index === index
                        text: modelData.name + " · " + root.t(!root.catalog || root.catalog.problem ? "unchecked" : modelData.state)
                        onClicked: root.select(index)
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: Util.alpha(root.ink, 0.18)
            }
            Label {
                text: root.row ? root.row.image : ""
                maximumLineCount: 2
                elide: Text.ElideRight
                color: root.accent
            }
            Label { text: root.row ? root.t("service." + root.row.id) : "" }
            Label {
                visible: text !== ""
                color: root.muted
                text: {
                    if (!root.row || root.catalog.problem) return ""
                    if (root.row.state !== "available") return root.t("guide." + root.row.state)
                    const lines = []
                    if (root.catalog.fresh) lines.push(root.t("initStack"))
                    if (!root.catalog.settings) lines.push(root.t("customStack"))
                    if (root.row.router) lines.push(root.t("includeRouter"))
                    if (root.row.id === "strata") lines.push(root.t("strataDownload"))
                    return lines.join("\n")
                }
            }
            RowLayout {
                visible: root.editable && root.row.id === "ollama"
                Label { text: root.t("acceleration") }
                Action { text: "CPU"; selected: !root.nvidia; onClicked: root.nvidia = false }
                Action {
                    text: "NVIDIA CDI"
                    enabled: !!root.catalog && root.catalog.nvidia
                    selected: root.nvidia
                    onClicked: root.nvidia = true
                }
            }
            Label {
                visible: root.editable && root.row.id === "ollama" && !root.catalog.nvidia && !root.catalog.problem
                color: root.muted
                text: root.t("cpuOnly")
            }
            RowLayout {
                visible: root.editable && root.row.id === "strata"
                Action {
                    text: "‹"
                    enabled: root.variants.length > 1
                    onClicked: root.variantIndex = (root.variantIndex + root.variants.length - 1) % root.variants.length
                }
                Label {
                    text: root.variant ? root.variant.title : ""
                    horizontalAlignment: Text.AlignHCenter
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }
                Action {
                    text: "›"
                    enabled: root.variants.length > 1
                    onClicked: root.variantIndex = (root.variantIndex + 1) % root.variants.length
                }
            }
            RowLayout {
                visible: root.editable && root.row.id === "strata"
                Label { text: root.t("contextSetting") }
                Repeater {
                    model: ["8k", "32k", "128k"]
                    Action {
                        required property string modelData
                        text: modelData
                        selected: root.context === modelData
                        onClicked: root.context = modelData
                    }
                }
            }
            RowLayout {
                visible: root.editable && root.row.id === "open-webui"
                Label { text: root.t("localhostPort") }
                TextInput {
                    id: port
                    objectName: "webPort"
                    Layout.preferredWidth: Style.space(92)
                    activeFocusOnTab: true
                    selectByMouse: true
                    maximumLength: 5
                    validator: IntValidator { bottom: 1024; top: 65535; locale: "C" }
                    color: acceptableInput ? root.ink : Commons.Color.urgent
                    font.family: Style.font.family
                    font.pixelSize: Style.font.body
                    padding: Style.space(8)
                    Rectangle {
                        anchors.fill: parent
                        color: Util.alpha(root.ink, 0.06)
                        border.color: port.activeFocus ? root.accent : root.muted
                        z: -1
                    }
                }
            }
            Label {
                visible: !!root.catalog && !!root.catalog.problem
                text: root.catalog ? root.catalog.problem : ""
                color: Commons.Color.urgent
            }
        }
        Label {
            visible: root.busy || root.finished
            horizontalAlignment: Text.AlignHCenter
            color: root.accent
            text: root.failure ? root.t("deployFailed") : root.progress
                ? root.progress.name + " · " + root.t(root.progress.stage) : root.t("checking")
        }
        RowLayout {
            visible: install.running && !!root.progress
            Layout.fillWidth: true
            Repeater {
                model: 4
                Rectangle {
                    required property int index
                    Layout.fillWidth: true
                    implicitHeight: Style.space(4)
                    color: root.progress && index <= root.stages.indexOf(root.progress.stage) ? root.accent : Util.alpha(root.ink, 0.15)
                }
            }
        }
        Label {
            visible: install.running
            horizontalAlignment: Text.AlignHCenter
            text: root.t("deployHint")
        }
        Label {
            visible: !!root.failure
            text: root.failure
            color: Commons.Color.urgent
            maximumLineCount: 4
            elide: Text.ElideRight
        }
        Item { Layout.fillHeight: true }
        Action {
            Layout.fillWidth: true
            visible: root.choosing && !root.catalog.problem && root.row.state === "available"
            enabled: root.allowed
            selected: true
            text: root.t("deploy")
            onClicked: root.review()
        }
        Action {
            Layout.fillWidth: true
            visible: !!root.failure || (!!root.catalog && !!root.catalog.problem)
            text: root.t("retry")
            onClicked: root.start()
        }
        Action {
            Layout.fillWidth: true
            visible: root.finished || (root.choosing && root.row.state !== "available" && root.backend.managed)
            text: root.t("services")
            onClicked: {
                root.backend.selectPage("services")
                root.leave()
            }
        }
    }

    ConfirmDialog {
        id: confirm
        anchors.fill: parent
        opened: !!root.confirmation
        message: root.message()
        cancelText: root.t("cancel")
        confirmText: root.t("deployShort")
        onOpenedChanged: {
            selectedIndex = 0
            if (opened) forceActiveFocus()
            else root.forceActiveFocus()
        }
        Keys.onPressed: function(event) { handleKey(event); event.accepted = true }
        onCanceled: root.confirmation = null
        onConfirmed: root.apply()
    }
}
