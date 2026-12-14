pragma Singleton
import QtQuick

QtObject {
    property var launch
    function alpha(color, opacity) { return Qt.rgba(color.r, color.g, color.b, opacity) }
    function execArgv(argv) { launch = argv }
}
