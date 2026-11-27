// The three bar islands, for the island and morph stages.
import QtQuick
import Lugh.UI

Item {
    id: bar
    property alias statusIsland: statusIsl
    property bool live: false          // the center island switches clock ↔ OSD on click
    property bool statusActive: false
    signal statusClicked()
    height: Theme.barHeight

    Island {
        x: Theme.islandSideMargin; y: Theme.islandMargin
        text: "Lugh menu"
        Image {
            source: GalleryState.logoUrl
            sourceSize: Qt.size(36, 36)
            width: 18; height: 18
            anchors.verticalCenter: parent.verticalCenter
        }
        Text { text: "Firefox"; font: Theme.typeLabel; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
        Rectangle { width: 1; height: 14; color: Theme.border; anchors.verticalCenter: parent.verticalCenter }
        Row {
            spacing: 6
            anchors.verticalCenter: parent.verticalCenter
            Repeater {
                model: 4
                Rectangle {
                    required property int index
                    width: index === 1 ? 16 : 6; height: 6; radius: 3
                    color: index === 1 ? Theme.accent : Theme.textMuted
                    opacity: index === 1 || index === 0 ? 1 : 0.5
                }
            }
        }
    }
    Island {
        anchors.horizontalCenter: parent.horizontalCenter
        y: Theme.islandMargin
        text: "Notifications and calendar"
        onClicked: if (bar.live) GalleryState.islandOsd = !GalleryState.islandOsd
        Icon {
            visible: bar.live && GalleryState.islandOsd
            name: "volume-2"; size: 16; anchors.verticalCenter: parent.verticalCenter
        }
        Slider {
            visible: bar.live && GalleryState.islandOsd
            compact: true; value: 0.64; width: 120
            anchors.verticalCenter: parent.verticalCenter
        }
        Text {
            text: bar.live && GalleryState.islandOsd ? "64" : "Tue 10 · 02:20"
            font: Theme.typeLabelTnum; color: Theme.text
            anchors.verticalCenter: parent.verticalCenter
        }
        Rectangle {
            visible: !(bar.live && GalleryState.islandOsd)
            width: 6; height: 6; radius: 3; color: Theme.accent
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    Island {
        id: statusIsl
        anchors.right: parent.right
        anchors.rightMargin: Theme.islandSideMargin
        y: Theme.islandMargin
        text: "Control center"
        active: bar.statusActive
        onClicked: bar.statusClicked()
        Text { text: "US"; font: Theme.typeLabel; color: Theme.textMuted; anchors.verticalCenter: parent.verticalCenter }
        Icon { name: "wifi"; size: 16; anchors.verticalCenter: parent.verticalCenter }
        Icon { name: "volume-2"; size: 16; anchors.verticalCenter: parent.verticalCenter }
        Icon { name: "battery-medium"; size: 16; anchors.verticalCenter: parent.verticalCenter }
        Text { text: "64"; font: Theme.typeLabelTnum; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
    }
}
