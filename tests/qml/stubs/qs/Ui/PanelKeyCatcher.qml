import QtQuick

Item {
    property bool blocked
    signal moveRequested(int dx, int dy)
    signal activateRequested(int modifiers)
    signal deleteRequested()
    signal closeRequested()
    signal tabRequested(int direction)
    signal textKey(string text)
}
