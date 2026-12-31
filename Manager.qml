pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as Controls
import qs.Commons
import qs.Commons as Commons
import qs.Ui

PanelKeyCatcher {
    id: root
    required property Engine backend
    required property Commons.Translations labels
    signal dismiss()
    readonly property color ink: Commons.Color.popups.text
    readonly property color accent: Commons.Color.accent
    readonly property color muted: Util.alpha(ink, 0.9)
    readonly property var rows: backend.rows
    readonly property string order: rows.map(r => r.id).join(" ")
    readonly property var ids: order ? order.split(" ") : []
    property string selection: ""
    readonly property int position: Math.max(0, ids.indexOf(selection))
    readonly property var current: rows[position] || null
    readonly property bool noMatch: !!current && !!current.incompatible
    readonly property string options: current ? current.actions.join(" ") : ""
    readonly property var actions: options ? options.split(" ") : []
    property int cursor: 0
    readonly property var choice: backend.confirmation
    readonly property var availableRelease: backend.release && backend.release.available ? backend.release : null
    property bool adding: false
    property bool addingService: false
    property bool updatingImage: false
    property bool settingsOpen: false
    property bool studioOpen: false
    function openStudio() {
        if (!blocked && backend.stack && !backend.pending) {
            studioOpen = true
            studio.open(current && current.external ? current.id : "")
        }
    }
    implicitHeight: studioOpen ? studio.implicitHeight : settingsOpen ? settings.implicitHeight : updatingImage ? images.implicitHeight : addingService ? setup.implicitHeight : adding ? add.implicitHeight : Math.max(Style.space(310), layout.implicitHeight)
    blocked: studioOpen || !!choice || settingsOpen || adding || addingService || updatingImage
    Keys.onEscapePressed: studioOpen ? studio.back() : settingsOpen ? settings.back() : updatingImage ? images.back() : addingService ? setup.back() : adding ? add.back() : dismiss()
    Connections {
        target: root.backend
        function onOpenedChanged() {
            if (root.studioOpen) studio.leave()
            if (root.settingsOpen) settings.back()
            add.confirming = false
            setup.confirmation = null
            if (images.confirmation && images.batch.length) root.updatingImage = false
            images.confirmation = null
        }
    }

    onOptionsChanged: cursor = 0
    onSelectionChanged: cursor = 0
    onIdsChanged: {
        if (!ids.includes(selection)) selection = ids[0] || ""
    }
    onMoveRequested: function(dx, dy) {
        if (dy && ids.length) {
            selection = ids[(position + dy + ids.length) % ids.length]
            models.positionViewAtIndex(position, ListView.Contain)
        } else if (dx && actions.length) {
            cursor = (cursor + dx + actions.length) % actions.length
        }
    }
    onActivateRequested: {
        if (actions[cursor] === "images") openImages(current)
        else if (actions[cursor] === "replace") openDownload(current)
        else if (current && actions[cursor]) backend.request(current.id, actions[cursor])
    }
    onDeleteRequested: if (current) backend.request(current.id, "remove")
    onCloseRequested: dismiss()
    onTabRequested: direction => backend.nextPage(direction)
    onTextKey: function(text) {
        if (text === "," && !backend.pending) settings.open()
        if (text === "l") openStudio()
        if (text === "r") reload()
        if (text === "i" && backend.servicesPage && backend.images) backend.checkImages()
        if (text === "a" && backend.servicesPage) updateAll()
        if (text === "d" && backend.servicesPage && backend.images)
            backend.imagePreference(backend.images.daily ? "manual" : "daily")
        if (text === "u") backend.checkRelease()
        if (text === "+" && backend.stack && !backend.pending) openCatalog()
        if (text === "s" && backend.hasCli && !backend.pending) openServices()
    }

    function updateAll() {
        if (!images.canBatch || blocked) return
        updatingImage = true
        images.reviewAll()
    }

    function openImages(row) {
        if (!row || backend.pending) return
        selection = row.id
        updatingImage = true
        images.start(row.service)
        images.forceActiveFocus()
    }

    function openServices() {
        addingService = true
        setup.start()
        setup.forceActiveFocus()
    }

    function openCatalog() {
        adding = true
        add.start()
        add.forceActiveFocus()
    }

    function openDownload(row) {
        if (!row || backend.pending) return
        selection = row.id
        adding = true
        add.load(row)
        add.forceActiveFocus()
    }

    function reload() {
        backend.failure = ""
        backend.checked = false
        backend.refresh()
    }

    function number(value, decimals) {
        return Commons.I18n.formatNumber(value, decimals || 0)
    }

    readonly property var rowIcons: ({launch: "", load: "", replace: "", unload: "", remove: "󰆴"})
    function inlineAction(action) {
        return action === "images" || !!root.rowIcons[action]
    }

    function facts(row) {
        if (row.incompatible) return row.runtime
        if (row.service) return row.image || row.health
        const parts = []
        if (row.external) {
            parts.push(row.runtime)
            if (row.quant) parts.push(row.quant)
            if (row.size) parts.push(labels.t("disk").arg(number(row.size / 1073741824, 1)))
        }
        if (row.host) parts.push(row.host)
        else if (backend.sharing) parts.push(labels.t("device"))
        if (row.memory !== null) {
            const size = labels.t(row.vram ? "vram" : "ram").arg(number(row.memory, 1))
            parts.push(row.measured ? labels.t("held").arg(size) : size)
        }
        if (row.context) parts.push(labels.t("context").arg(number(row.context / 1024)))
        if (row.speed && !row.progress) parts.push(labels.t("speed").arg(number(row.speed)))
        if (row.progress && row.progress.rate) parts.unshift(labels.t("rate").arg(number(row.progress.rate / 1e6, 1)))
        return parts.join(" · ")
    }

    function details(row) {
        if (row.service) {
            if (row.service === "litellm" && backend.stack && backend.stack.fallback)
                return labels.t("fallback").arg(backend.stack.fallback)
            return labels.t("service." + row.service)
        }
        if (row.external) {
            const budget = []
            if (row.budgetVram) budget.push(labels.t("vram").arg(number(row.budgetVram, 1)))
            if (row.budgetRam) budget.push(labels.t("ram").arg(number(row.budgetRam, 1)))
            const lines = [row.id]
            if (budget.length) lines.push(labels.t("budget").arg(budget.join(" · ")))
            if (row.runtime === "strata") lines.push(labels.t("strataFiles"))
            return lines.join("\n")
        }
        if (row.state === "gpuLimit")
            return labels.t("gpuReason").arg(number(row.gpuNeeded, 1)).arg(number(row.gpuTotal, 1))
        if (row.state === "unsupported") return labels.t("runtimeReason").arg(row.device)
        if (row.state === "incompatible") return row.reason || labels.t("unknownReason")
        if (backend.sharing) return row.host ? row.dns + "/" + row.recipe : row.id
        const parts = [row.id]
        if (row.download) {
            const size = row.download < 0.1 ? labels.t("smallDownload").arg(number(Math.ceil(row.download * 1024)))
                : labels.t("download").arg(number(row.download, 1))
            parts.push(row.installed && row.actions.includes("update") ? labels.t("updateSize").arg(size) : size)
        }
        if (row.publisher) parts.push(labels.t("thirdParty").arg(row.publisher))
        return parts.join(" · ")
    }

    function warning(row) {
        if (row.contention) return labels.t("contention")
        if (row.error) return row.error
        if (!row.blocked) return ""
        if (row.needs && backend.free !== null && row.needs > backend.free)
            return labels.t("needs").arg(number(row.needs, 1))
        return labels.t("blocked")
    }

    component Label: Text {
        textFormat: Text.PlainText
        color: root.ink
        font.family: Style.font.family
        font.pixelSize: Style.font.body
        elide: Text.ElideRight
    }

    component Action: Button {
        foreground: root.ink
        horizontalPadding: Style.space(9)
        verticalPadding: Style.space(6)
        opacity: enabled ? 1 : 0.55
    }

    ColumnLayout {
        id: layout
        visible: !root.studioOpen && !root.settingsOpen && !root.adding && !root.addingService && !root.updatingImage
        anchors.fill: parent
        spacing: Style.space(10)

        RowLayout {
            Layout.fillWidth: true
            Column {
                Layout.fillWidth: true
                spacing: Style.space(4)
                RowLayout {
                    width: parent.width
                    spacing: Style.space(10)
                    Label {
                        Layout.maximumWidth: parent.width - release.implicitWidth - parent.spacing
                        text: root.labels.t("title")
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: Style.font.body
                        font.pixelSize: Style.font.heading
                        font.bold: true
                    }
                    Action {
                        id: release
                        text: root.backend.version ? "v" + root.backend.version : ""
                        enabled: !!root.backend.release && !root.backend.pending
                        iconSpinning: root.backend.pending === "check"
                        iconText: iconSpinning ? "󰑐" : ""
                        tooltipText: root.labels.t("updates")
                        foreground: root.muted
                        horizontalPadding: Style.space(4)
                        verticalPadding: Style.space(2)
                        onClicked: root.backend.checkRelease()
                    }
                    Item { Layout.fillWidth: true }
                }
                Label {
                    width: parent.width
                    color: root.muted
                    visible: text !== ""
                    text: {
                        const parts = []
                        if (root.backend.free !== null) parts.push(root.labels.t("freeRam").arg(root.number(root.backend.free, 1)))
                        const info = root.backend.status
                        if (info && Number.isFinite(info.vram_free_gib))
                            parts.push(root.labels.t("freeVram").arg(root.number(info.vram_free_gib, 1)))
                        return parts.join(" · ")
                    }
                }
            }
            Action {
                iconText: "󰒓"
                tooltipText: root.labels.t("settings") + "  ,"
                enabled: !root.backend.pending
                onClicked: settings.open()
            }
            Action {
                iconText: "󰑐"
                tooltipText: root.labels.t("refresh")
                iconSpinning: root.backend.loading
                enabled: !root.backend.loading
                onClicked: root.reload()
            }
        }

        Rectangle {
            visible: !!root.availableRelease
            Layout.fillWidth: true
            implicitHeight: releaseRow.implicitHeight + Style.space(16)
            radius: Style.cornerRadius
            color: Util.alpha(root.accent, 0.12)

            RowLayout {
                id: releaseRow
                anchors.fill: parent
                anchors.margins: Style.space(8)
                spacing: Style.space(8)
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: root.availableRelease ? root.labels.t("newVersion").arg(root.availableRelease.latest)
                        + (root.availableRelease.owner ? "\n" + root.availableRelease.owner : "") : ""
                }
                Action {
                    visible: !!root.availableRelease && !root.availableRelease.owner
                    enabled: !root.backend.pending
                    bordered: true
                    foreground: root.accent
                    text: root.backend.pending === "upgrade" ? root.labels.t("updating") : root.labels.t("upgrade")
                    onClicked: root.backend.checkRelease()
                }
            }
        }

        RowLayout {
            visible: root.backend.hasCli
            Layout.fillWidth: true
            spacing: Style.space(6)
            Action {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                foreground: root.accent
                bordered: true
                iconText: "󰐊"
                text: root.labels.t("studio")
                tooltipText: root.labels.t("studio") + "  L"
                enabled: !!root.backend.stack && !root.backend.pending
                onClicked: root.openStudio()
            }
            Action {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                enabled: !!root.backend.stack && !root.backend.pending
                text: "+ " + root.labels.t("addModel")
                onClicked: root.openCatalog()
            }
            Action {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                enabled: !root.backend.pending
                text: "+ " + root.labels.t("addService")
                onClicked: root.openServices()
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Style.space(4)
            Action {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                visible: root.backend.managed
                text: root.labels.t("models")
                selected: root.backend.modelsPage
                onClicked: root.backend.selectPage("models")
            }
            Action {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                visible: root.backend.managed
                text: root.labels.t("services")
                selected: root.backend.servicesPage
                onClicked: root.backend.selectPage("services")
            }
            Action {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                text: root.backend.managed ? "Omarchy" : root.labels.t("device")
                selected: !root.backend.sharing && !root.backend.modelsPage && !root.backend.servicesPage
                onClicked: root.backend.selectPage("native")
            }
            Action {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                text: root.labels.t("network")
                selected: root.backend.sharing
                onClicked: root.backend.selectPage("network")
            }
        }

        Label {
            Layout.fillWidth: true
            visible: text !== ""
            color: root.backend.problem ? Commons.Color.urgent : root.muted
            wrapMode: Text.Wrap
            maximumLineCount: 3
            text: {
                if (root.backend.problem) return root.backend.problem
                if (root.backend.pending) return root.labels.t("busy").arg(root.backend.target)
                if (root.backend.checked && root.backend.release && !root.availableRelease)
                    return root.labels.t(root.backend.release.latest ? "currentVersion" : "noRelease")
                if (root.backend.modelsPage && root.backend.stack.errors)
                    return root.labels.t("offlineRuntime").arg(root.backend.stack.errors)
                if (root.noMatch) return root.labels.t("noMatch")
                if (!root.backend.sharing) return ""
                if (!root.backend.network) return root.labels.t("loading")
                return root.labels.t(root.backend.network.can_share ? "networkHint" : "unavailable")
            }
        }

        RowLayout {
            visible: root.backend.servicesPage && !!root.backend.images
            Layout.fillWidth: true
            enabled: !root.backend.imageChecking && !root.backend.pending
            Action {
                Layout.fillWidth: true
                text: root.labels.t(root.backend.imageChecking ? "checkingImages" : "checkImages")
                onClicked: root.backend.checkImages()
            }
            Action {
                enabled: images.canBatch
                foreground: enabled ? root.accent : root.muted
                text: root.labels.t("updateAll") + (images.updates.length ? " (" + images.updates.length + ")" : "")
                tooltipText: root.labels.t("batch")
                onClicked: root.updateAll()
            }
            Action {
                selected: !!root.backend.images && root.backend.images.daily
                text: root.labels.t("daily")
                tooltipText: root.labels.t("schedule")
                onClicked: root.backend.imagePreference(selected ? "manual" : "daily")
            }
        }

        ListView {
            id: models
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: Math.max(Style.space(94), Math.min(count, 6) * (rowHeight + spacing))
            readonly property int rowHeight: Style.space(62)
            clip: true
            spacing: Style.space(3)
            boundsBehavior: Flickable.StopAtBounds
            model: root.ids
            currentIndex: root.position
            highlightMoveDuration: 0
            Controls.ScrollBar.vertical: Controls.ScrollBar {}
            Label {
                anchors.centerIn: parent
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                visible: !models.count && !root.backend.problem
                color: root.muted
                text: root.labels.t(root.backend.loading ? "loading" : root.backend.sharing ? "emptyNetwork" : root.backend.managed && (root.backend.modelsPage || root.backend.servicesPage) ? "emptyStack" : "empty")
            }
            delegate: Rectangle {
                id: tile
                required property int index
                readonly property var row: root.rows[index] || null
                readonly property bool chosen: root.position === index
                width: models.width - Style.space(6)
                height: models.rowHeight
                radius: Style.cornerRadius
                color: chosen ? Util.alpha(root.accent, 0.14) : hover.hovered ? Util.alpha(root.ink, 0.06) : "transparent"
                border.width: chosen ? 1 : 0
                border.color: Util.alpha(root.accent, 0.6)
                HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        root.selection = tile.row.id
                        root.cursor = 0
                    }
                }
                Row {
                    id: controls
                    anchors.right: parent.right
                    anchors.rightMargin: Style.space(6)
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property string options: tile.row ? tile.row.actions.filter(root.inlineAction).join(" ") : ""
                    Repeater {
                        model: controls.options ? controls.options.split(" ") : []
                        Action {
                            required property string modelData
                            readonly property bool imageAction: modelData === "images"
                            readonly property string latest: tile.row && tile.row.latest || ""
                            enabled: !root.backend.pending
                            selected: tile.chosen && root.actions[root.cursor] === modelData
                            iconText: imageAction ? (latest ? "󰁞" : "󰑐") : root.rowIcons[modelData]
                            tooltipText: imageAction ? (latest ? root.labels.t("upgradeable").arg(latest) : root.labels.t("versions"))
                                : modelData === "launch" ? root.labels.t("launch").arg(root.labels.t(root.backend.harness))
                                : root.labels.t(modelData)
                            foreground: modelData === "remove" ? Commons.Color.urgent
                                : latest || ["launch", "load", "replace"].includes(modelData) ? root.accent : root.ink
                            onClicked: {
                                root.selection = tile.row.id
                                if (imageAction) root.openImages(tile.row)
                                else if (modelData === "replace") root.openDownload(tile.row)
                                else root.backend.request(tile.row.id, modelData)
                            }
                        }
                    }
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: controls.left
                    anchors.margins: Style.space(10)
                    spacing: Style.space(4)
                    RowLayout {
                        width: parent.width
                        spacing: Style.space(6)
                        Label {
                            Layout.fillWidth: true
                            font.pixelSize: Style.font.subtitle
                            font.bold: true
                            text: tile.row ? tile.row.name : ""
                        }
                        Label {
                            color: root.accent
                            font.pixelSize: Style.font.bodySmall
                            text: {
                                const r = tile.row
                                if (!r) return ""
                                const tags = []
                                if (r.service === "litellm") tags.push(root.labels.t("studio.router"))
                                if (r.pinned) tags.push(root.labels.t("pinned"))
                                if (r.recommended && !root.backend.sharing) tags.push(root.labels.t("recommended"))
                                if (r.shared) tags.push(root.labels.t("shared"))
                                if (r.paired) tags.push(root.labels.t("paired"))
                                return tags.join(" · ")
                            }
                        }
                    }
                    RowLayout {
                        width: parent.width
                        Label {
                            Layout.fillWidth: true
                            font.pixelSize: Style.font.bodySmall
                            color: root.muted
                            text: tile.row ? root.facts(tile.row) : ""
                        }
                        Rectangle {
                            implicitWidth: Style.space(6)
                            implicitHeight: implicitWidth
                            radius: width / 2
                            color: stateLabel.color
                        }
                        Label {
                            id: stateLabel
                            font.pixelSize: Style.font.bodySmall
                            color: !tile.row ? root.muted : tile.row.state === "failed" || tile.row.blocked ? Commons.Color.urgent
                                : ["running", "healthy", "loaded"].includes(tile.row.state) || tile.row.progress ? root.accent : root.muted
                            text: tile.row ? root.labels.t(tile.row.state)
                                + (tile.row.progress ? " " + root.number(tile.row.progress.fraction * 100) + "%" : "") : ""
                        }
                    }
                }
                Rectangle {
                    visible: !!tile.row && !!tile.row.progress
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: Style.space(3)
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: parent.width - Style.space(20)
                    height: Style.space(3)
                    color: Util.alpha(root.ink, 0.16)
                    Rectangle {
                        height: parent.height
                        anchors.left: parent.left
                        width: parent.visible && tile.row && tile.row.progress ? parent.width * tile.row.progress.fraction : 0
                        color: root.accent
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 1
            color: Util.alpha(root.ink, 0.18)
        }
        Label {
            Layout.fillWidth: true
            visible: !!root.current
            text: root.current ? root.details(root.current) : ""
            wrapMode: Text.Wrap
            maximumLineCount: 3
        }
        Label {
            Layout.fillWidth: true
            visible: text !== ""
            text: root.current ? root.warning(root.current) : ""
            color: Commons.Color.urgent
            wrapMode: Text.Wrap
            maximumLineCount: 3
        }
        Flow {
            Layout.fillWidth: true
            Layout.preferredHeight: implicitHeight
            spacing: Style.space(4)
            visible: root.actions.some(action => !root.inlineAction(action))
            Repeater {
                model: root.actions
                Action {
                    required property string modelData
                    required property int index
                    visible: !root.inlineAction(modelData)
                    text: root.labels.t(modelData)
                    enabled: !root.backend.pending
                    selected: index === root.cursor
                    onClicked: root.backend.request(root.current.id, modelData)
                }
            }
        }
        Label {
            Layout.fillWidth: true
            color: root.muted
            font.pixelSize: Style.font.caption
            text: root.labels.t(root.noMatch ? "browseKeys" : "keys")
        }
    }

    PanelKeyCatcher {
        id: settings
        focus: visible
        anchors.fill: parent
        visible: root.settingsOpen
        implicitHeight: preferences.implicitHeight
        property string choice: ""
        function open() {
            choice = root.backend.preferredHarness
            root.backend.saveFailed = false
            root.settingsOpen = true
            forceActiveFocus()
        }
        function back() {
            root.settingsOpen = false
            root.forceActiveFocus()
        }
        function select(name) {
            choice = name
            root.backend.saveHarness(name)
            if (!root.backend.saveFailed) back()
        }
        function toggle() { choice = choice === "pi" ? "opencode" : "pi" }
        onMoveRequested: toggle()
        onTabRequested: toggle()
        onActivateRequested: select(choice)
        onCloseRequested: back()
        onTextKey: text => { if (text === ",") back() }

        ColumnLayout {
            id: preferences
            width: parent.width
            spacing: Style.space(10)
            RowLayout {
                Layout.fillWidth: true
                Label {
                    Layout.fillWidth: true
                    text: root.labels.t("settings")
                    font.pixelSize: Style.font.heading
                    font.bold: true
                }
                Action {
                    iconText: ""
                    text: root.labels.t("back")
                    onClicked: settings.back()
                }
            }
            Label {
                Layout.fillWidth: true
                text: root.labels.t("harness")
                font.bold: true
            }
            RowLayout {
                Layout.fillWidth: true
                Repeater {
                    model: ["opencode", "pi"]
                    Action {
                        required property string modelData
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        selected: settings.choice === modelData
                        iconText: root.backend.preferredHarness === modelData ? "" : ""
                        text: root.labels.t(modelData)
                        onClicked: settings.select(modelData)
                    }
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: root.backend.saveFailed ? Commons.Color.urgent : root.muted
                text: root.labels.t(root.backend.saveFailed ? "saveFailed" : root.backend.stack ? "harnessHint" : "piOnly")
            }
        }
    }

    ImageUpdates {
        id: images
        visible: root.updatingImage
        anchors.fill: parent
        backend: root.backend
        labels: root.labels
        onLeave: {
            root.updatingImage = false
            root.forceActiveFocus()
        }
    }

    AddService {
        id: setup
        visible: root.addingService
        anchors.fill: parent
        backend: root.backend
        labels: root.labels
        onLeave: {
            root.addingService = false
            root.forceActiveFocus()
        }
    }

    AddModel {
        id: add
        visible: root.adding
        anchors.fill: parent
        backend: root.backend
        labels: root.labels
        onLeave: {
            root.adding = false
            root.forceActiveFocus()
        }
    }

    Studio {
        id: studio
        anchors.fill: parent
        visible: root.studioOpen
        backend: root.backend
        labels: root.labels
        onLeave: {
            root.studioOpen = false
            root.forceActiveFocus()
        }
        onReplaceModel: target => {
            leave()
            root.openDownload(target)
        }
        onSetup: services => {
            leave()
            if (services) root.openServices()
            else root.openCatalog()
        }
    }

    ConfirmDialog {
        id: dialog
        anchors.fill: parent
        opened: !!root.choice
        onOpenedChanged: {
            selectedIndex = 0
            if (opened) forceActiveFocus()
            else root.forceActiveFocus()
        }
        Keys.onPressed: function(event) {
            handleKey(event)
            event.accepted = true
        }
        message: {
            if (!root.choice) return ""
            if (root.choice.action === "upgrade") return root.labels.t("confirm.upgrade").arg(root.choice.version)
            const row = root.choice.row
            const action = root.choice.action
            const target = row.service || (row.external ? row.id : row.host ? row.dns + "/" + row.recipe : row.recipe)
            const key = row.external && action === "remove" ? "removeExternal" : action
            let prompt = root.labels.t("confirm." + key).arg(target)
            if (action === "remove" && row.pinned) prompt += "\n" + root.labels.t("defaultWarning")
            return prompt
        }
        cancelText: root.labels.t("cancel")
        confirmText: root.choice ? root.labels.t(root.choice.action) : ""
        onCanceled: root.backend.confirmation = null
        onConfirmed: root.backend.confirm()
    }
}
