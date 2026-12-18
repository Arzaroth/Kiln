import QtQuick
import qs.Commons

Window {
    id: window
    width: 660
    height: 460
    visible: true
    color: "#202531"
    Translations { id: strings }
    Engine {
        id: engine
        status: ({models: {alpha: {recipe: "alpha", kind: "text", unit: "active", sub_state: "running"}}})
        recipes: [{id: "alpha", kind: "text", available: true, memory_kind: "ram"},
                  {id: "beta", kind: "text", available: true, memory_kind: "ram"}]
        memory: ({alpha: 3})
    }
    Manager {
        anchors.fill: parent
        anchors.margins: 16
        backend: engine
        labels: strings
    }
    Timer {
        interval: 350
        running: true
        onTriggered: window.contentItem.grabToImage(image => Qt.exit(image.saveToFile("scene.png") ? 0 : 1))
    }
}
