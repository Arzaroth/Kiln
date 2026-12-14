import QtQuick

Item {
    property bool opened
    property int selectedIndex
    property string message
    property string cancelText
    property string confirmText
    signal confirmed()
    signal canceled()
    function handleKey(event) { canceled() }
}
