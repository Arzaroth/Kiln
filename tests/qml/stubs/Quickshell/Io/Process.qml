import QtQuick

Item {
    property var command
    property bool running: false
    property QtObject stdout
    property QtObject stderr
    property bool stdinEnabled: false
    property string input
    signal started()
    signal exited(int code, int exitStatus)
    property int sent: 0
    onRunningChanged: if (running) started()
    function write(text) {
        if (!stdinEnabled) throw new Error("closed input " + command)
        input = text
    }
    function signal(value) { sent = value }

    function finish(data, code = 0) {
        if (!running) throw new Error("idle process " + command)
        if ("text" in stdout) stdout.text = JSON.stringify(data)
        else if ("text" in stderr) stderr.text = data
        else stderr.read(data)
        running = false
        exited(code, 0)
    }
}
