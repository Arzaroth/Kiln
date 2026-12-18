pragma Singleton
import QtQuick

QtObject {
    property var commands: []
    function execDetached(argv) { commands.push(argv) }
    function env(name) { return "/fake" }
}
