pragma ComponentBehavior: Bound

import QtQuick
import qs.Commons
import qs.Ui

Panel {
    id: root
    moduleName: "arzaroth.local-models"
    ipcTarget: moduleName
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    Translations { id: strings; directory: Qt.resolvedUrl("i18n") }
    Engine {
        id: engine
        opened: root.opened
        onCloseRequested: root.close()
    }

    ShellIpc {
        target: root.ipcTarget + ".info"
        function refresh(): void { engine.refresh() }
        function status(): string {
            return JSON.stringify({
                version: engine.version,
                loading: engine.loading,
                models: engine.stack ? engine.stack.models.length : null,
                services: engine.stack ? engine.stack.services.length : null,
                recipes: engine.recipes.length,
                rows: engine.rows.length
            })
        }
    }

    BarIconButton {
        id: button
        anchors.fill: parent
        bar: root.bar
        text: "󰍛"
        tooltipText: strings.t("title")
        onPressed: root.toggle()
    }

    KeyboardPanel {
        id: panel
        anchorItem: button
        owner: root
        bar: root.bar
        open: root.opened
        yielding: engine.pending === "setup" || engine.pending === "share"
        focusTarget: loadedContent
        contentWidth: fittedContentWidth(Style.space(484))
        contentHeight: fittedContentHeight(loadedContentHeight, Style.space(680))
        content: Manager {
            backend: engine
            labels: strings
            onDismiss: root.close()
        }
    }
}
