pragma Singleton
import QtQuick

QtObject {
    function formatNumber(value, decimals) { return value.toFixed(decimals) }
}
