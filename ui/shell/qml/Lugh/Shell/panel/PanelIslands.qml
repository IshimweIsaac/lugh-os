// Publishes the panel's geometry to ShellState in screen coordinates while
// `publish`: logoIsland = start button, centerIsland = clock, statusIsland =
// tray, panelRect = the resting pill, panelReserved = the room the panel
// takes at the bottom when shown. Overlays open just above them.
import QtQuick
import Lugh.Shell

Item {
    id: islands

    required property Item panel     // the Panel
    required property Item pillItem  // its pill (item rects are mapped through it)
    required property Item startItem
    required property Item trayItem
    property bool publish: true

    readonly property Item p: panel
    // The pill's resting top, in screen coordinates. The panel window is
    // anchored to the bottom edge, so its top sits at screenHeight − height.
    readonly property real _top: p.screenHeight - p.height + p._pillRestY
    // Item rect in the resting pill → screen rect.
    function _toScreen(item) {
        if (!item || !item.visible) return Qt.rect(0, 0, 0, 0);
        const o = item.mapToItem(pillItem, 0, 0);
        return Qt.rect(Math.round(p._pillX + o.x), Math.round(_top + o.y), Math.round(item.width), Math.round(item.height));
    }
    // Everything the rects depend on (mapToItem itself is not a binding).
    readonly property var _geom: [p.width, p.height, p.screenHeight, p.barHeight, p._pillW, startItem.parent.x,
                                  startItem.parent.width, startItem.x, startItem.width, trayItem.x, trayItem.width, trayItem.clockItem.width]
    readonly property rect _startRect: {
        _geom;
        return startItem.visible ? _toScreen(startItem)
            : Qt.rect(p._pillX + p._pad, _top + (p.barHeight - p._btnH) / 2, p._btnH, p._btnH);
    }
    readonly property rect _clockRect: { _geom; return _toScreen(trayItem.clockItem); }
    readonly property rect _trayRect: { _geom; return _toScreen(trayItem); }
    readonly property rect _panelRect: Qt.rect(p._pillX, _top, p._pillW, p.barHeight)

    // RestoreNone: when the active output changes, the panel that stops
    // publishing must not write its old values back over the new one's.
    Binding { target: ShellState; property: "logoIsland"; value: islands._startRect; when: islands.publish; restoreMode: Binding.RestoreNone }
    Binding { target: ShellState; property: "centerIsland"; value: islands._clockRect; when: islands.publish; restoreMode: Binding.RestoreNone }
    Binding { target: ShellState; property: "statusIsland"; value: islands._trayRect; when: islands.publish; restoreMode: Binding.RestoreNone }
    Binding { target: ShellState; property: "panelRect"; value: islands._panelRect; when: islands.publish; restoreMode: Binding.RestoreNone }
    // Not exclusiveZone: auto-hidden, the panel reserves nothing for windows
    // but is revealed under every open overlay, which must stand above it.
    Binding { target: ShellState; property: "panelReserved"; value: islands.p.barHeight + islands.p.bottomMargin; when: islands.publish; restoreMode: Binding.RestoreNone }
}
