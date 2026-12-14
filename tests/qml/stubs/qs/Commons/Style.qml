pragma Singleton
import QtQuick

QtObject {
    property var font: ({family: "sans-serif", heading: 16, body: 14, subtitle: 14, bodySmall: 12, caption: 10})
    property int cornerRadius: 4
    function space(n) { return n }
}
