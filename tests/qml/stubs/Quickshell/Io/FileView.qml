import QtQuick

Item {
    property string path
    property bool watchChanges
    property bool printErrors
    property string contents: "MemAvailable: 5242880 kB"
    signal loaded()
    signal fileChanged()
    function reload() { loaded() }
    function text() { return contents }
}
