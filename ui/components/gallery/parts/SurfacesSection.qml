import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secSurfaces
    name: "surfaces"
    title: "Card, GlassPanel and Shadow"
    caption: "Cards hold app content; glass is only for the shell (bar, dock, launcher, control center), "
        + "with the blur done by the compositor. Shadows come in three soft, neutral levels."

    RowLayout {
        Layout.fillWidth: true
        spacing: Theme.space16
        Repeater {
            model: [
                { t: "Plain", b: "Surface, 1 px border, radiusMd.", e: false, i: false },
                { t: "Elevated", b: "Adds the menu-level shadow.", e: true, i: false },
                { t: "Interactive", b: "Hover, press and keyboard focus.", e: false, i: true }
            ]
            Card {
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredHeight: 104
                elevated: modelData.e
                interactive: modelData.i
                property string galleryRing: modelData.i ? "self" : ""
                ColumnLayout {
                    width: parent.width
                    spacing: Theme.space4
                    Text { text: modelData.t; font: Theme.typeTitle3; color: Theme.text }
                    Text {
                        Layout.fillWidth: true
                        text: modelData.b + (modelData.i ? " (focus shown)" : "")
                        font: Theme.typeBody; color: Theme.textMuted; wrapMode: Text.Wrap
                    }
                }
            }
        }
    }

    Backdrop {
        Layout.fillWidth: true
        implicitHeight: 248

        GlassPanel {
            x: 20; y: 20
            width: parent.width - 40; height: 34
            radius: Theme.radiusMd
            elevation: "menu"
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Theme.space12
                anchors.rightMargin: Theme.space12
                spacing: Theme.space12
                Image { source: GalleryState.logoUrl; sourceSize: Qt.size(16, 16); Layout.preferredWidth: 16; Layout.preferredHeight: 16 }
                Text { text: "Files"; font: Theme.typeBodyStrong; color: Theme.text }
                Text { text: "Edit   View   Go"; font: Theme.typeBody; color: Theme.textMuted }
                Item { Layout.fillWidth: true }
                Icon { name: "wifi"; size: 16 }
                Icon { name: "volume-2"; size: 16 }
                Icon { name: "battery-medium"; size: 16 }
                Text { text: "Wed 10 Nov  09:41"; font: Theme.typeBodyTnum; color: Theme.text }
            }
        }
        Repeater {
            model: [["menu", Theme.radiusMd], ["popover", Theme.radiusLg], ["window", Theme.radiusXl]]
            GlassPanel {
                required property var modelData
                required property int index
                x: 20 + index * ((parent.width - 40 + 16) / 3)
                y: 76
                width: (parent.width - 40 - 32) / 3
                height: 148
                radius: modelData[1]
                elevation: modelData[0]
                ColumnLayout {
                    x: Theme.space16; y: Theme.space16
                    width: parent.width - 2 * Theme.space16
                    spacing: Theme.space4
                    Text { text: "Glass · " + modelData[0]; font: Theme.typeTitle3; color: Theme.text }
                    Text {
                        Layout.fillWidth: true
                        text: "radius " + modelData[1] + ". Muted text has to stay readable on the brightest part of the wallpaper."
                        font: Theme.typeBody; color: Theme.textMuted; wrapMode: Text.Wrap
                        lineHeight: Theme.lineBody
                    }
                }
            }
        }
    }

    Stage {
        Layout.fillWidth: true
        implicitHeight: 152
        Repeater {
            model: [["menu", Theme.radiusMd], ["popover", Theme.radiusLg], ["window", Theme.radiusLg]]
            Item {
                required property var modelData
                required property int index
                x: 28 + index * ((parent.width - 56 + 32) / 3)
                y: 28
                width: (parent.width - 56 - 64) / 3
                height: 88
                Shadow { target: shBox; radius: modelData[1]; elevation: modelData[0] }
                Rectangle {
                    id: shBox
                    anchors.fill: parent
                    radius: modelData[1]
                    color: Theme.surface
                    Text {
                        anchors.centerIn: parent
                        text: "Shadow · " + modelData[0]
                        font: Theme.typeBodyStrong; color: Theme.text
                    }
                }
            }
        }
    }
}
