import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secDrawers
    name: "drawers"
    title: "Drawer"
    caption: "Expands in place; the height springs and neighbours glide with it. Collapsed content is not rendered. "
        + "The chevron toggles each one here."

    RowLayout {
        Layout.fillWidth: true
        spacing: Theme.space16
        Repeater {
            model: [false, true]
            ColumnLayout {
                required property bool modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                spacing: Theme.space8
                Cap { text: modelData ? "Expanded" : "Collapsed" }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: drawerBody.implicitHeight + 2 * Theme.space12
                    radius: Theme.radiusMd
                    color: Theme.bg
                    border.width: 1
                    border.color: Theme.border
                    Column {
                        id: drawerBody
                        x: Theme.space12; y: Theme.space12
                        width: parent.width - 2 * Theme.space12
                        spacing: Theme.space8
                        VolumeDrawer { width: parent.width; expanded: modelData }
                        Slider { width: parent.width; compact: true; iconName: "sun"; value: 0.8 }
                        Text { text: "64% · 3 h 40"; font: Theme.typeCaptionTnum; color: Theme.textMuted }
                    }
                }
            }
        }
    }
}
