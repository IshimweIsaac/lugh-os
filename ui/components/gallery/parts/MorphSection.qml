import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secMorph
    name: "morph"
    title: "MorphPanel"
    caption: "Panels grow out of the island you touched and settle with the liquid spring; closing is quicker, "
        + "with no overshoot. Click the status island (or the header switch) to replay. The chevron opens the "
        + "drawer and the panel grows with it. Reduce motion turns it into a 100 ms fade."

    Backdrop {
        id: morphStage
        Layout.fillWidth: true
        implicitHeight: 560
        BarIslands {
            id: morphBar
            width: parent.width
            statusActive: GalleryState.liquidOpen
            onStatusClicked: GalleryState.liquidOpen = !GalleryState.liquidOpen
        }
        MorphPanel {
            anchors.fill: parent
            open: GalleryState.liquidOpen
            originRect: Qt.rect(morphBar.statusIsland.x, morphBar.statusIsland.y,
                                morphBar.statusIsland.width, morphBar.statusIsland.height)
            targetRect: Qt.rect(morphStage.width - 320 - Theme.islandSideMargin, Theme.barHeight, 320,
                                ccBody.implicitHeight + 2 * Theme.space12)
            Column {
                id: ccBody
                x: Theme.space12; y: Theme.space12
                width: parent.width - 2 * Theme.space12
                spacing: Theme.space12
                CcGrid { width: parent.width; forceFocus: false }
                VolumeDrawer {
                    width: parent.width
                    expanded: GalleryState.liquidDrawer
                    onExpandedChanged: GalleryState.liquidDrawer = expanded
                }
                Slider { width: parent.width; compact: true; iconName: "sun"; iconTooltip: "Night light"; value: 0.8 }
                RowLayout {
                    width: parent.width
                    spacing: Theme.space4
                    Icon { name: "battery-medium"; size: 16; color: Theme.textMuted }
                    Text {
                        Layout.fillWidth: true
                        text: "64% · 3 h 40"
                        font: Theme.typeCaptionTnum; color: Theme.textMuted
                    }
                    IconButton { iconName: "lock"; tooltip: "Lock"; size: 28; iconSize: 16 }
                    IconButton { iconName: "power"; tooltip: "Power"; size: 28; iconSize: 16 }
                }
            }
        }
        Text {
            x: Theme.space24
            anchors.bottom: parent.bottom
            anchors.bottomMargin: Theme.space16
            width: parent.width - 320 - 3 * Theme.space24
            text: "origin: status island rect, radius 18  →  target: 320 px, radiusXl\n"
                + "content fades in from 40% progress, fully visible at 85%"
            font: Theme.typeCaption
            lineHeight: Theme.lineBody
            color: Theme.text
            wrapMode: Text.Wrap
        }
    }
}
