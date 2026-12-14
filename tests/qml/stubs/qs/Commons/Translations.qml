import QtQuick

QtObject {
    property url directory
    function t(key) {
        return /^(confirm\.|vram|ram|held|context|speed|rate|smallDownload|download|updateSize|thirdParty|needs|freeRam|freeVram|busy)/.test(key)
            ? key + " %1" : key
    }
}
