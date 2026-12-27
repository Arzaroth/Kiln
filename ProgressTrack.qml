pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.Commons
import qs.Commons as Commons

Rectangle {
    id: track
    objectName: "track"
    required property bool opened
    property real fraction: 0
    property real sweep: 0
    readonly property bool moving: opened && visible && track.fraction === 0
    Layout.fillWidth: true
    implicitHeight: Style.space(5)
    color: Util.alpha(Commons.Color.popups.text, 0.16)
    clip: true
    Rectangle {
        x: track.fraction > 0 ? 0 : (parent.width + width) * track.sweep - width
        width: parent.width * (track.fraction > 0 ? track.fraction : 0.3)
        height: parent.height
        color: Commons.Color.accent
    }
    NumberAnimation on sweep {
        running: track.moving
        from: 0
        to: 1
        duration: 1600
        loops: Animation.Infinite
    }
}
