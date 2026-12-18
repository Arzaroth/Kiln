import QtQuick

Item {
    property color foreground
    property int horizontalPadding
    property int verticalPadding
    property string text
    property string iconText
    property string tooltipText
    property bool iconSpinning
    property bool bordered
    property bool selected
    property bool focusable
    implicitHeight: 28
    implicitWidth: 80
    signal clicked()
}
