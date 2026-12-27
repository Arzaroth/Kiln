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
    property string service: ""
    property var confirmation: null
    onConfirmationChanged: backend.imageConfirming = !!confirmation
    property string selectedTag: ""
    readonly property int index: Math.max(0, versions.indexOf(selectedTag))
    property string stage: ""
    property string versionChange: ""
    property string failure: ""
    readonly property var row: backend.services.find(s => s.service === service) || null
    readonly property var offer: row && row.imageOffer
    readonly property var rollback: row && row.rollback
    readonly property var versions: offer ? offer.versions : []
    readonly property string tag: versions[index] || ""
    readonly property bool skipped: !!tag && row.skipped === tag
    readonly property bool busy: !!backend.pending || backend.imageChecking
    readonly property bool canUpdate: !!tag && row.state !== "stopped" && !busy
    readonly property var updates: Models.imageBatch(backend.services)
    readonly property bool canBatch: backend.opened && !busy && !backend.imageProblem && updates.length > 0
    property var batch: []
    property var stages: ({})
    implicitHeight: confirmation ? Math.max(Style.space(batch.length ? 480 : 340), layout.implicitHeight)
        : layout.implicitHeight

    function t(key) { return labels.t(key) }
    function start(name) {
        batch = []
        service = name
        stage = ""
        failure = ""
        selectedTag = versions[0] || ""
        if (!offer && !rollback) backend.checkImages()
    }
    function reviewAll() {
        service = ""
        stage = ""
        failure = ""
        stages = ({})
        batch = updates
        confirmation = {batch:batch}
    }
    function back() {
        if (job.running) backend.closeRequested()
        else leave()
    }
    function choose(delta) {
        if (versions.length && !busy && !confirmation)
            selectedTag = versions[(index + delta + versions.length) % versions.length]
    }
    function selection(undo) {
        if (busy || !backend.opened || (undo ? !rollback : !canUpdate)) return null
        return {service:service, undo:undo, tag:undo ? rollback.tag : tag,
            token:undo ? rollback.token : offer.token, identity:row.identity}
    }
    function review(undo) {
        if (batch.length) return
        confirmation = selection(undo)
    }
    function apply() {
        const plan = confirmation
        confirmation = null
        const valid = plan && (plan.batch
            ? canBatch && JSON.stringify(plan.batch) === JSON.stringify(updates)
            : JSON.stringify(plan) === JSON.stringify(selection(plan.undo)))
        if (!valid) {
            failure = t("imageChanged")
            return
        }
        backend.pending = "image"
        backend.failure = ""
        backend.target = plan.batch ? t("updateAll") : row.name
        versionChange = plan.batch ? "" : row.image.split(":").pop() + " → " + plan.tag
        stage = ""
        failure = ""
        job.command = plan.batch
            ? [backend.cli, "images", "update-all", "--data", JSON.stringify(plan.batch), "--apply"]
            : [backend.cli, "images", plan.undo ? "rollback" : "update", service,
                plan.tag, "--token", plan.token, "--apply"]
        job.running = true
    }
    function skip() {
        if (tag && !busy)
            backend.imagePreference(skipped ? "unskip" : "skip", [service, tag, "--token", offer.token])
    }
    onVersionsChanged: if (!versions.includes(selectedTag)) selectedTag = versions[0] || ""
    Keys.onEscapePressed: back()
    Keys.onUpPressed: choose(-1)
    Keys.onDownPressed: choose(1)
    Keys.onReturnPressed: review(false)

    Process {
        id: job
        objectName: "imageInstall"
        stdout: SplitParser {
            onRead: function(line) {
                try {
                    const value = JSON.parse(line)
                    if (!["pullImage", "configureService", "startContainer",
                        "healthCheck", "healthy", "running"].includes(value.stage)) return
                    if (root.batch.some(item => item.service === value.service)) {
                        root.stages[value.service] = value.stage
                        root.stagesChanged()
                    } else if (value.service === root.service) root.stage = value.stage
                } catch (error) {}
            }
        }
        stderr: StdioCollector { id: errors; waitForEnd: true }
        onExited: function(code, status) {
            if (code || status) {
                root.failure = Models.clean(errors.text, 240) || root.t("deployFailed")
                root.stage = ""
            } else if (root.batch.length) root.stage = "imagesUpdated"
            root.backend.pending = ""
            root.backend.target = ""
            root.backend.selectPage("services")
            root.backend.refresh()
        }
    }

    component Label: Text {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        color: Commons.Color.popups.text
        font.family: Style.font.family
        font.pixelSize: Style.font.body
        wrapMode: Text.Wrap
    }

    component Action: Button {
        foreground: Commons.Color.popups.text
        horizontalPadding: Style.space(8)
        verticalPadding: Style.space(7)
        focusable: true
        opacity: enabled ? 1 : 0.55
    }

    ColumnLayout {
        id: layout
        anchors.fill: parent
        spacing: Style.space(10)
        enabled: !root.confirmation
        visible: !root.confirmation || !root.batch.length
        RowLayout {
            Action {
                text: job.running ? root.t("hideService") : "‹ " + root.t("back")
                onClicked: root.back()
            }
            Label {
                text: root.batch.length ? root.t("updateAll") : root.row ? root.row.name : root.service
                font.bold: true
                horizontalAlignment: Text.AlignHCenter
            }
            Action {
                visible: !root.batch.length && !job.running
                iconText: "󰑐"
                iconSpinning: root.backend.imageChecking
                enabled: !root.busy
                tooltipText: root.t("checkImages")
                onClicked: {
                    root.failure = ""
                    root.stage = ""
                    root.backend.checkImages()
                }
            }
        }
        Repeater {
            model: root.batch
            delegate: Label {
                required property var modelData
                readonly property string status: root.stages[modelData.service] || ""
                readonly property bool complete: status === "healthy" || status === "running"
                text: Models.imageSummary(modelData) + "\n" + root.t(root.failure && !complete
                    ? (status ? "failed" : "notStarted") : status || "queued")
                color: complete ? Commons.Color.accent : Commons.Color.popups.text
            }
        }
        Label {
            visible: !!text
            text: job.running ? root.versionChange : root.row ? root.row.image : ""
        }
        Label {
            visible: !!text
            color: root.failure || root.backend.imageProblem || root.backend.failure ? Commons.Color.urgent : Commons.Color.accent
            text: {
                if (root.failure || root.backend.imageProblem || root.backend.failure) return root.failure || root.backend.imageProblem || root.backend.failure
                if (root.backend.imageChecking) return root.t("checkingImages")
                if (root.stage) return root.t(root.stage)
                if (root.batch.length) return ""
                if (job.running) return root.t("checking")
                if (!root.row) return root.t("imageChanged")
                if (!root.offer) return root.t("checkAgain")
                if (root.offer.problem) return root.t(root.offer.problem === "registryFailed" ? "registryFailed" : "unsupportedImage")
                if (!root.tag) return root.t("imageCurrent")
                return root.row.state === "stopped" ? root.t("startFirst") : root.t("selectVersion")
            }
        }
        ProgressTrack {
            opened: root.backend.opened
            visible: job.running
        }
        ListView {
            id: list
            visible: count > 0 && !job.running
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(count, 5) * Style.space(36)
            clip: true
            currentIndex: root.index
            model: root.versions
            highlightMoveDuration: 0
            boundsBehavior: Flickable.StopAtBounds
            delegate: Action {
                required property string modelData
                required property int index
                width: list.width
                height: Style.space(36)
                selected: root.index === index
                enabled: !root.busy
                focusable: false
                text: modelData + (root.row && root.row.skipped === modelData ? " · " + root.t("skipped") : "")
                onClicked: root.selectedTag = modelData
            }
        }
        RowLayout {
            visible: !!root.tag && !job.running
            Action {
                Layout.fillWidth: true
                enabled: !root.busy
                text: root.t(root.skipped ? "unskip" : "skip")
                onClicked: root.skip()
            }
            Action {
                Layout.fillWidth: true
                enabled: root.canUpdate
                selected: true
                text: root.t("imageUpdate")
                onClicked: root.review(false)
            }
        }
        Action {
            Layout.fillWidth: true
            visible: !!root.rollback && !job.running
            enabled: !root.busy
            text: root.rollback ? root.t("previousImage").arg(root.rollback.tag) : ""
            onClicked: root.review(true)
        }
    }
    ConfirmDialog {
        id: dialog
        anchors.fill: parent
        opened: !!root.confirmation
        message: {
            if (!root.confirmation) return ""
            const prompt = root.confirmation.batch
                ? root.t("confirm.updateAll") + "\n" + root.batch.map(Models.imageSummary).join("\n")
                : root.t(root.confirmation.undo ? "confirm.rollbackImage" : "confirm.imageUpdate")
                    .arg(root.service).arg(root.confirmation.tag)
            return prompt + "\n" + root.t("migrationWarning")
        }
        cancelText: root.t("cancel")
        confirmText: root.t(root.confirmation && root.confirmation.undo ? "rollbackImage" : "update")
        onOpenedChanged: {
            selectedIndex = 0
            if (opened) forceActiveFocus()
            else root.forceActiveFocus()
        }
        Keys.onPressed: function(event) { handleKey(event); event.accepted = true }
        onCanceled: {
            root.confirmation = null
            if (root.batch.length) root.leave()
        }
        onConfirmed: root.apply()
    }
}
