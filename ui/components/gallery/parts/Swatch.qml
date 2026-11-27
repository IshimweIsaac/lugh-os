import QtQuick
import QtQuick.Layouts
import Lugh.UI

ColumnLayout {
    id: sw
    property string token
    readonly property color value: Theme[token]
    spacing: Theme.space4
    Layout.preferredWidth: 104
    Rectangle {
        implicitWidth: 104
        implicitHeight: 52
        radius: Theme.radiusSm
        color: sw.value
        border.width: 1
        border.color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.12)
    }
    Text { text: sw.token; font: Theme.typeCaption; color: Theme.text }
    Text {
        text: String(sw.value).toUpperCase()
        font.family: Theme.fontMono
        font.pixelSize: 11
        color: Theme.textMuted
    }
}
