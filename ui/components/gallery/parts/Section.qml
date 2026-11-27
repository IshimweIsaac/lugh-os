// A labeled section: typeTitle2 title, muted caption, content on a surface.
import QtQuick
import QtQuick.Layouts
import Lugh.UI

ColumnLayout {
    id: sec
    property string name
    property string title
    property string caption
    property bool shown: GalleryState.shows(name)
    default property alias body: panel.data

    visible: shown
    spacing: Theme.space8
    Layout.fillWidth: true

    RowLayout {
        Layout.fillWidth: true
        spacing: Theme.space12
        Text {
            text: sec.title
            font: Theme.typeTitle2
            color: Theme.text
            Accessible.role: Accessible.Heading
        }
        Item { Layout.fillWidth: true }
        Text {
            text: "--section " + sec.name
            font: Theme.typeMono
            color: Theme.textMuted
            opacity: 0.8
        }
    }
    Text {
        Layout.fillWidth: true
        Layout.bottomMargin: Theme.space8
        visible: text !== ""
        text: sec.caption
        font: Theme.typeBody
        lineHeight: Theme.lineBody
        color: Theme.textMuted
        wrapMode: Text.Wrap
    }
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: panel.implicitHeight + 2 * Theme.space24
        color: Theme.surface
        border.width: 1
        border.color: Theme.border
        radius: Theme.radiusLg
        ColumnLayout {
            id: panel
            x: Theme.space24
            y: Theme.space24
            width: parent.width - 2 * Theme.space24
            spacing: Theme.space16
        }
    }
}
