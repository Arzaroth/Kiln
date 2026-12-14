import QtQuick

Item {
    property var command
    property bool running: false
    property QtObject stdout
    property QtObject stderr
    signal exited(int code, int exitStatus)

    function finish(data, code = 0) {
        if (!running) throw new Error("idle process " + command)
        if ("text" in stdout) stdout.text = JSON.stringify(data)
        else stderr.read(data)
        running = false
        exited(code, 0)
    }
}
