// One workspace in the overview: a miniature screen (wallpaper, window
// tiles, hover/drop feedback) over a label (number badge, name, count).
import QtQuick
import Lugh.UI
import Lugh.Shell

Item {
    id: card
    required property Item ov      // the Overview
    required property int modelData
    required property int index
    property int offset: 0          // strip cards: index in `cells` = offset + index
    readonly property bool wallReady: wall.ready
    readonly property int wsId: modelData
    readonly property rect cell: card.ov.cellRect(offset + index)
    readonly property var wins: card.ov.windowsByWs[wsId] || []
    readonly property bool active: wsId === Services.wm.activeWorkspace
    readonly property bool isSelected: wsId === card.ov.selected
    readonly property bool isDrop: card.ov.dragWin !== null && card.ov.dropWs === wsId
    readonly property int matches: card.ov._q === "" ? wins.length : card.ov.matchCount(wsId)
    readonly property bool dimmed: card.ov._q !== "" && matches === 0

    // Enter / exit: the active card zooms out of the screen, the others
    // scale up from 0.96. Reduced motion: fade only.
    readonly property real t: card.ov.reveal
    readonly property real _zoom: active && !Theme.reduceMotion ? 0.45 * (1 - t) : 0
    readonly property real _scale: Theme.reduceMotion ? 1 : active ? 1 : 0.96 + 0.04 * t

    x: cell.x * (1 - _zoom)
    y: cell.y * (1 - _zoom)
    width: cell.width + _zoom * (card.ov.width - cell.width)
    height: cell.height + _zoom * (card.ov.height - cell.height)
    scale: _scale
    // The zooming active card is opaque by a third of the way, so the
    // cards it still overlaps don't show through it.
    opacity: (_zoom > 0 || (active && !Theme.reduceMotion) ? Math.min(1, 3 * t) : t) * (dimmed ? 0.45 : 1)
    visible: card.ov.reveal > 0
    z: active ? 2 : 1

    Accessible.role: Accessible.Button
    Accessible.name: {
        const n = wins.length;
        let s = card.ov.wsName(wsId) + ", " + (n === 0 ? qsTr("empty") : n === 1 ? qsTr("1 window") : qsTr("%1 windows").arg(n));
        if (active) s += ", " + qsTr("current");
        return s;
    }

    // Keyboard selection ring (outside the card).
    Rectangle {
        anchors.fill: screenRect
        anchors.margins: -(Theme.focusRingOffset + 3)
        radius: screenRect.radius + Theme.focusRingOffset + 3
        color: "transparent"
        border.width: 3
        border.color: Theme.focusRing
        visible: card.isSelected && card.ov.dragWin === null
    }

    // The miniature screen.
    Rectangle {
        id: screenRect
        width: card.width
        height: card.height
        radius: Theme.radiusMd
        color: Theme.surface2
        clip: true

        Wallpaper {
            id: wall
            anchors.fill: parent
            _useRepo: card.ov.previewArt
        }
        // Hover / drop feedback.
        Rectangle {
            anchors.fill: parent
            color: card.isDrop ? Theme.selectedBg
                 : cardMouse.containsMouse && card.ov.dragWin === null ? Qt.rgba(1, 1, 1, Theme.dark ? 0.06 : 0.12)
                 : "transparent"
            Behavior on color { ColorAnimation { duration: Theme.dur(Theme.durMicro) } }
        }

        MouseArea {
            id: cardMouse
            anchors.fill: parent
            hoverEnabled: true
            enabled: card.ov.open
            cursorShape: Qt.PointingHandCursor
            onClicked: card.ov.switchTo(card.wsId)
        }

        // Windows.
        Repeater {
            model: card.wins
            delegate: OverviewWindow {
                ov: card.ov
                cardWidth: screenRect.width
                cardHeight: screenRect.height
                count: card.wins.length
            }
        }

        // Empty.
        Rectangle {
            anchors.centerIn: parent
            visible: card.wins.length === 0 && screenRect.height > 60
            width: emptyText.implicitWidth + 2 * Theme.space12
            height: 24
            radius: 12
            color: Qt.rgba(0, 0, 0, 0.42)
            Text {
                id: emptyText
                anchors.centerIn: parent
                text: qsTr("No windows")
                font: Theme.typeCaption
                color: "#FFFFFF"
            }
        }

        // Active: accent ring inside the card edge.
        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: "transparent"
            border.width: card.active ? 2 : 1
            border.color: card.active ? Theme.accent : card.isDrop ? Theme.accent : Theme.glassBorder
        }
    }

    // Label: number badge, name, window count.
    Item {
        y: screenRect.height
        width: screenRect.width
        height: card.ov.labelHeight
        opacity: card._zoom > 0 ? Math.max(0, 1 - card._zoom * 4) : 1

        Rectangle {
            id: badge
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: 2
            width: 22
            height: 22
            radius: 6
            color: card.active ? Theme.accent : Theme.dark ? Qt.rgba(1, 1, 1, 0.1) : Qt.rgba(0, 0, 0, 0.07)
            Text {
                anchors.centerIn: parent
                text: card.wsId
                font: Theme.typeCaptionTnum
                color: card.active ? Theme.onAccent : Theme.text
            }
        }
        Text {
            anchors.left: badge.right
            anchors.leftMargin: Theme.space8
            anchors.right: count.visible ? count.left : parent.right
            anchors.rightMargin: count.visible ? Theme.space8 : 0
            anchors.verticalCenter: badge.verticalCenter
            text: card.ov.wsName(card.wsId)
            elide: Text.ElideRight
            maximumLineCount: 1
            font: card.active || card.isSelected ? Theme.typeBodyStrong : Theme.typeBody
            color: Theme.text
        }
        Text {
            id: count
            anchors.right: parent.right
            anchors.verticalCenter: badge.verticalCenter
            // Narrow cards (4 × 4 on a small screen, the strip): the name
            // gets the room; the count stays in the accessible name.
            visible: screenRect.width >= 200
            text: {
                const n = card.wins.length;
                if (card.ov._q !== "") return qsTr("%1 of %2").arg(card.matches).arg(n);
                return n === 0 ? qsTr("Empty") : n === 1 ? qsTr("1 window") : qsTr("%1 windows").arg(n);
            }
            font: Theme.typeCaption
            color: Theme.textMuted
        }
    }
}
