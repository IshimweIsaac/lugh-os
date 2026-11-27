// Control center › quick settings: heading with the edit pencil / Done, the
// two-column tile grid (cc.tileIds), in edit mode the chips that add the
// rest, then the Wi-Fi, Bluetooth and Power mode drawers. Drag a tile (or
// Shift+arrows) to reorder; the drag state lives in cc (_dragFrom/_dragTo).
import QtQuick
import Lugh.UI

Column {
    id: section

    property var cc
    readonly property alias tiles: tiles
    readonly property alias doneButton: doneButton
    readonly property alias wifiDrawer: wifiDrawer
    readonly property alias bluetoothDrawer: bluetoothDrawer
    readonly property alias powerDrawer: powerDrawer

    // Height without drawers, with tiles `tileH` px tall (for the auto-fit).
    function restingHeight(tileH) {
        const rows = Math.ceil(cc.tileIds.length / 2);
        return heading.height + (rows > 0 ? spacing + rows * tileH + (rows - 1) * cc.tileGap : 0)
             + (cc.editing ? spacing + addColumn.implicitHeight : 0);
    }

    spacing: Theme.space8

    Item {
        id: heading
        width: parent.width
        height: 28

        Text {
            x: Theme.space4
            anchors.verticalCenter: parent.verticalCenter
            text: section.cc.editing ? qsTr("Edit quick settings") : qsTr("Quick settings")
            font: Theme.typeCaption
            color: Theme.textMuted
            Accessible.role: Accessible.Heading
        }
        IconButton {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: !section.cc.editing
            size: 28; iconSize: 14
            iconName: "pencil"
            tooltip: qsTr("Edit quick settings")
            onClicked: {
                const kb = visualFocus;
                section.cc.setEditing(true);
                if (kb) Qt.callLater(() => doneButton.forceActiveFocus(Qt.TabFocusReason));
            }
        }
        Button {
            id: doneButton
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: section.cc.editing
            size: "sm"
            variant: "primary"
            text: qsTr("Done")
            onClicked: section.cc.setEditing(false)
        }
    }

    Item {
        id: grid
        readonly property var cc: section.cc
        readonly property int rows: Math.ceil(cc.tileIds.length / 2)
        width: parent.width
        height: rows > 0 ? rows * cc.tileHeight + (rows - 1) * cc.tileGap : 0
        visible: rows > 0

        Repeater {
            id: tiles
            model: grid.cc.tileIds

            QuickTile {
                id: tile
                required property string modelData
                required property int index
                readonly property var cc: grid.cc
                readonly property var meta: cc.tileMeta(modelData)
                readonly property int slot: cc._slotOf(index)

                key: modelData
                label: meta.label
                sub: meta.sub
                iconName: meta.icon
                on: meta.on
                hasDrawer: meta.drawer !== ""
                drawerOpen: hasDrawer && cc.drawer === meta.drawer
                editing: cc.editing
                width: cc.tileWidth
                height: cc.tileHeight
                x: dragging ? cc._tileX(index) + dragOffset.x : cc._tileX(slot)
                y: dragging ? cc._tileY(index) + dragOffset.y : cc._tileY(slot)
                focusPolicy: cc.tileKey === modelData ? Qt.StrongFocus : Qt.ClickFocus

                Behavior on x { enabled: !tile.dragging && !Theme.reduceMotion; NumberAnimation { duration: Theme.durSmall; easing.type: Easing.OutCubic } }
                Behavior on y { enabled: !tile.dragging && !Theme.reduceMotion; NumberAnimation { duration: Theme.durSmall; easing.type: Easing.OutCubic } }

                onActiveFocusChanged: if (activeFocus) cc.tileFocus = modelData
                onActivated: cc.toggleTile(modelData)
                onDrawerRequested: cc.openPage(meta.drawer, visualFocus)
                onRemoveRequested: cc.removeTile(modelData)
                onMoveRequested: step => cc.moveTile(modelData, index + step, true)
                onNavigate: (dx, dy) => cc._navigate(index, dx, dy)
                onDraggingChanged: if (dragging) { cc._dragFrom = index; cc._dragTo = index; }
                onDragOffsetChanged: {
                    if (!dragging) return;
                    const n = cc.tileIds.length;
                    const cx = cc._tileX(index) + dragOffset.x + width / 2;
                    const cy = cc._tileY(index) + dragOffset.y + height / 2;
                    const col = cx < cc.tileWidth + cc.tileGap / 2 ? 0 : 1;
                    const row = Math.max(0, Math.min(grid.rows - 1, Math.floor(cy / (cc.tileHeight + cc.tileGap))));
                    cc._dragTo = Math.max(0, Math.min(n - 1, row * 2 + col));
                }
                onDropped: {
                    const to = cc._dragTo;
                    cc._dragFrom = -1;
                    cc._dragTo = -1;
                    if (to >= 0 && to !== index) cc.moveTile(modelData, to, false);
                }
            }
        }
    }

    // Edit mode: what can be added.
    Column {
        id: addColumn
        visible: section.cc.editing
        width: parent.width
        spacing: Theme.space4

        Text {
            x: Theme.space4
            text: section.cc.spareIds.length > 0 ? qsTr("Add") : qsTr("Every control is shown")
            font: Theme.typeCaption
            color: Theme.textMuted
        }
        Flow {
            width: parent.width
            spacing: 6
            Repeater {
                model: section.cc.editing ? section.cc.spareIds : []
                Chip {
                    required property string modelData
                    objectName: "add:" + modelData
                    iconName: "plus"
                    text: section.cc.tileMeta(modelData).label
                    Accessible.name: qsTr("Add %1").arg(text)
                    onClicked: section.cc.addTile(modelData)
                }
            }
        }
    }

    WifiDrawer { id: wifiDrawer; cc: section.cc; width: parent.width; visible: implicitHeight > 0.5 }
    BluetoothDrawer { id: bluetoothDrawer; cc: section.cc; width: parent.width; visible: implicitHeight > 0.5 }
    PowerDrawer { id: powerDrawer; cc: section.cc; width: parent.width; visible: implicitHeight > 0.5 }
}
