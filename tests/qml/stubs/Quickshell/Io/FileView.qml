import QtQuick

Item {
    property string path
    property bool watchChanges
    property bool printErrors
    property bool blockAllReads
    property bool blockWrites
    property string contents: "MemAvailable: 5242880 kB"
    signal loaded()
    signal fileChanged()
    signal saveFailed()
    function setText(value) { contents = value }
    function reload() { loaded() }
    function text() { return contents }
}
