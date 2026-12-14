import QtQuick

QtObject {
    property string path
    property string text
    function reread() { text = path.endsWith("/agent") ? "local" : "alpha" }
}
