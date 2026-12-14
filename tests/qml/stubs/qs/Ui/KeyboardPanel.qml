import QtQuick

Loader {
    property Item anchorItem
    property Item owner
    property var bar
    property bool open
    property bool yielding
    property Item focusTarget
    property real contentWidth
    property real contentHeight
    property alias content: loader.sourceComponent
    property Item loadedContent: item
    property real loadedContentHeight: item ? item.implicitHeight : 0
    id: loader
    width: contentWidth
    height: contentHeight
    function fittedContentWidth(n) { return n }
    function fittedContentHeight(n, limit) { return Math.min(n, limit) }
}
