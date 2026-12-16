import QtQuick

QtObject {
    property url directory
    function t(key) {
        if (["gpuReason", "confirm.imageUpdate", "confirm.rollbackImage"].includes(key)) return key + " %1 %2"
        return /^(launch|upgradeable|previousImage|newVersion|budget|fallback|disk|offlineRuntime|runtimeReason|confirm\.|vram|ram|held|context|speed|rate|smallDownload|download|updateSize|thirdParty|needs|freeRam|freeVram|busy)/.test(key)
            ? key + " %1" : key
    }
}
