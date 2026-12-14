import QtQuick

Item {
    property bool blocked
    signal moveRequested(int dx, int dy)
    signal activateRequested()
    signal deleteRequested()
    signal closeRequested()
    signal tabRequested()
    signal textKey(string text)
}
