// A window drawn inside an OverviewCard: placed by its geometry, or
// auto-arranged when unknown; click activates, drag moves it, hover shows close.
import QtQuick
import Lugh.UI
import Lugh.Shell

Rectangle {
    id: tile
    required property Item ov      // the Overview
    required property var modelData
    required property int index
    property real cardWidth
    property real cardHeight
    property int count
    readonly property var w: modelData
    readonly property bool known: w.width > 0 && w.height > 0 && w.monitorWidth > 0 && w.monitorHeight > 0
    readonly property bool match: tile.ov._matches(w)

    // Auto-arrangement when the geometry is unknown.
    readonly property int _cols: Math.ceil(Math.sqrt(count))
    readonly property int _rows: Math.ceil(count / _cols)
    readonly property real _cw: cardWidth / _cols
    readonly property real _ch: cardHeight / _rows
    readonly property real sx: cardWidth / Math.max(1, w.monitorWidth)
    readonly property real sy: cardHeight / Math.max(1, w.monitorHeight)

    x: known ? Math.max(0, Math.min(cardWidth - width, w.x * sx)) : (index % _cols) * _cw + _cw * 0.08
    y: known ? Math.max(0, Math.min(cardHeight - height, w.y * sy)) : Math.floor(index / _cols) * _ch + _ch * 0.08
    width: known ? Math.max(24, Math.min(cardWidth, w.width * sx)) : _cw * 0.84
    height: known ? Math.max(18, Math.min(cardHeight, w.height * sy)) : _ch * 0.84
    radius: Math.max(3, Math.min(8, width * 0.04))
    color: Theme.dark ? "#2A2926" : "#FBFAF8"
    border.width: 1
    border.color: tileMouse.containsMouse ? Theme.accent : (w.focused ? Theme.border : Theme.glassBorder)
    opacity: (tile.ov.dragWin && tile.ov.dragWin.winId === w.winId ? 0.3 : 1) * (match ? 1 : 0.28)
    z: index

    Accessible.role: Accessible.Button
    Accessible.name: (w.title || w.appName) + " — " + w.appName

    // Title strip.
    Rectangle {
        width: parent.width
        height: Math.min(14, parent.height * 0.14)
        radius: parent.radius
        color: Theme.dark ? "#34322E" : "#ECEAE5"
        visible: parent.height > 40
        Rectangle {   // square the bottom corners of the strip
            anchors.bottom: parent.bottom
            width: parent.width
            height: parent.radius
            color: parent.color
        }
    }
    Column {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: parent.height > 40 ? 4 : 0
        width: parent.width - 2 * Theme.space8
        spacing: Theme.space4
        AppIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            size: Math.round(Math.max(14, Math.min(44, Math.min(tile.width, tile.height) * 0.36)))
            iconName: tile.w.icon
            fallbackText: tile.w.appName
        }
        Text {
            width: parent.width
            visible: tile.height >= 64 && tile.width >= 72
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            text: tile.w.title || tile.w.appName
            font: Theme.typeCaption
            color: Theme.text
        }
    }

    MouseArea {
        id: tileMouse
        anchors.fill: parent
        hoverEnabled: true
        enabled: tile.ov.open
        cursorShape: pressed && tile.ov.dragWin ? Qt.ClosedHandCursor : Qt.PointingHandCursor
        property point _start
        onPressed: mouse => _start = Qt.point(mouse.x, mouse.y)
        onPositionChanged: mouse => {
            if (!pressed) return;
            if (tile.ov.dragWin === null && Math.hypot(mouse.x - _start.x, mouse.y - _start.y) < 8) return;
            if (tile.ov.dragWin === null) tile.ov.dragWin = tile.w;
            tile.ov.dragTo(mapToItem(tile.ov, mouse.x, mouse.y));
        }
        onReleased: mouse => {
            if (tile.ov.dragWin === null) return;
            const win = tile.ov.dragWin.winId, ws = tile.ov.dropWs;
            tile.ov.dragWin = null;
            tile.ov.dropWs = 0;
            if (ws > 0 && !(tile.ov.windowsByWs[ws] || []).some(x => x.winId === win))
                tile.ov.moveWindow(win, ws);
        }
        onCanceled: { tile.ov.dragWin = null; tile.ov.dropWs = 0; }
        onClicked: if (tile.ov.dragWin === null) tile.ov.activateWindow(tile.w.winId)
    }

    // Close button on hover.
    Rectangle {
        id: closeBtn
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: -6
        width: 22
        height: 22
        radius: 11
        visible: (tileMouse.containsMouse || closeMouse.containsMouse) && tile.ov.dragWin === null && tile.width >= 40
        color: closeMouse.containsMouse ? Theme.danger : (Theme.dark ? "#3A3834" : "#FFFFFF")
        border.width: 1
        border.color: closeMouse.containsMouse ? Theme.danger : Theme.border
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close %1").arg(tile.w.title || tile.w.appName)
        Icon {
            anchors.centerIn: parent
            name: "x"
            size: 12
            color: closeMouse.containsMouse ? Theme.onDanger : Theme.text
        }
        MouseArea {
            id: closeMouse
            anchors.fill: parent
            anchors.margins: -4
            hoverEnabled: true
            onClicked: tile.ov.closeWindow(tile.w.winId)
        }
    }
}
