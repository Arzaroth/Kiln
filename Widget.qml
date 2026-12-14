pragma ComponentBehavior: Bound

import QtQuick
import qs.Commons
import qs.Commons as Commons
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
        function reading(value) {
            if (value === null) return "?"
            return value > 0 && value < 0.05 ? "<" + Commons.I18n.formatNumber(0.1, 1)
                : Commons.I18n.formatNumber(value, 1)
        }
        function memoryText() {
            if (engine.sampling) return strings.t("loading")
            const usage = engine.modelMemory
            if (usage.ram === null && usage.vram === null)
                return strings.t(usage.partial ? "memoryUnknown" : "noLoadedModels")
            const ram = strings.t("ram").arg(reading(usage.ram))
            const vram = strings.t("vram").arg(reading(usage.vram))
            return ram + " · " + vram + (usage.partial ? "\n" + strings.t("partialMemory") : "")
        }
        tooltipText: strings.t("title") + "\n" + memoryText()
        onTooltipHoveredChanged: if (tooltipHovered) engine.sampleMemory()
        onTooltipTextChanged: if (tooltipHovered && bar) bar.showTooltip(button, tooltipText)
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
