// The panel's middle group: pinned + running apps (Services.apps.dock) in a
// horizontal list that scrolls when it overflows (icons fade at the clipped
// edges), then the Trash. Geometry, magnify and input come from `panel`.
import QtQuick
import Lugh.UI
import Lugh.Shell
import "../dock"

Item {
    id: group
    required property Item panel   // the Panel
    readonly property alias list: list
    readonly property alias trash: trash
    x: group.panel._appsXTarget
    width: group.panel._listW + group.panel._tailW
    height: parent.height
    Behavior on x {
        enabled: group.panel._ready && !Theme.reduceMotion
        LiquidSpring { epsilon: Theme.springEpsilon }
    }

    ListView {
        id: list
        y: -group.panel._topRoom
        width: group.panel._listWTarget
        height: group.panel._topRoom + group.panel.barHeight
        orientation: ListView.Horizontal
        spacing: group.panel._spacing
        interactive: group.panel._overflow
        clip: group.panel._overflow
        cacheBuffer: 100000
        model: group.panel._model
        keyNavigationEnabled: false
        boundsBehavior: Flickable.StopAtBounds

        WheelHandler {
            enabled: group.panel._overflow
            onWheel: event => {
                const d = event.angleDelta.y !== 0 ? event.angleDelta.y : event.angleDelta.x;
                list.contentX = Math.max(0, Math.min(list.contentWidth - list.width, list.contentX - d / 2));
            }
        }

        delegate: Tile {
            id: app
            required property int index
            required property var model
            readonly property string appId: model.appId

            restX: group.x + list.x + x - list.contentX
            iconName: model.icon
            label: model.name
            running: model.running && ShellSettings.panelShowRunningIndicator
            windows: model.windows
            launching: model.launching
            attention: model.attention
            leadingDivider: group._dividerBefore(index, group.panel._pinned)
            focusedApp: Services.wm.focusedAppId === appId
            forceHover: group.panel._debugHoverIndex === index
            accessibleName: group._describe(label, model.running, windows, launching, attention)

            onActivated: Services.apps.activate(appId)
            onMiddleClicked: Services.apps.launch(appId)
            onContextRequested: group.panel._openMenu(index)
            Component.onDestruction: group.panel._tileGone(app)
        }

        // The group opens first (its width springs), then the icon grows in.
        add: Transition {
            SequentialAnimation {
                PropertyAction { property: "opacity"; value: 0 }
                PauseAnimation { duration: Theme.reduceMotion ? 0 : 110 }
                ParallelAnimation {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.dur(Theme.durSmall) }
                    LiquidSpring { property: "scale"; from: Theme.reduceMotion ? 1 : 0.5; to: 1; epsilon: 0.002 }
                }
            }
        }
        remove: Transition {
            NumberAnimation { property: "opacity"; to: 0; duration: Theme.dur(Theme.durSmall) }
            NumberAnimation { property: "scale"; to: Theme.reduceMotion ? 1 : 0.5; duration: Theme.durSmall; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easeStandard }
        }
        displaced: Transition {
            NumberAnimation { property: "x"; duration: Theme.dur(Theme.durLarge); easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easeStandard }
            NumberAnimation { properties: "opacity,scale"; to: 1; duration: Theme.durMicro }
        }
    }

    // Scrolling list: the icons fade out at the clipped edges.
    component EdgeFade: Rectangle {
        property bool leading: true
        y: group.panel._tilePad + 1
        width: 24
        height: group.panel._size - 2
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: leading ? 0 : 1; color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, Theme.dark ? 0.9 : 0.95) }
            GradientStop { position: leading ? 1 : 0; color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, 0) }
        }
    }
    EdgeFade { x: list.x; visible: group.panel._overflow && list.contentX > 0.5 }
    EdgeFade { x: list.x + list.width - width; leading: false; visible: group.panel._overflow && list.contentX < list.contentWidth - list.width - 0.5 }

    Tile {
        id: trash
        readonly property bool full: Services.trash !== undefined && Services.trash.full === true
        restX: group.x + x
        x: group.panel._listW + (group.panel._n > 0 ? group.panel._spacing : 0)
        y: -group.panel._topRoom
        iconName: full ? "user-trash-full" : "user-trash"
        label: qsTr("Trash")
        leadingDivider: group.panel._n > 0
        forceHover: group.panel._debugHoverIndex === list.count
        accessibleName: full ? qsTr("Trash, has items") : qsTr("Trash")

        onActivated: group.panel._openTrash()
        onContextRequested: group.panel._openMenu(list.count)
    }

    // An app tile or the Trash: sized by the panel, magnified around the
    // pointer (`restX`: the tile's resting x in pill coordinates).
    component Tile: DockItem {
        id: tile
        property real restX: 0
        readonly property real _cx: restX + centerX
        readonly property Item _p: group.panel
        iconSize: _p._size
        padding: _p._tilePad
        bottomPadding: _p.barHeight - _p._tilePad - _p._size
        topRoom: _p._topRoom
        artScale: _p._magnify ? _p._maxMag : 1
        hoverPlate: !_p._magnify
        mag: _p._magAmount > 0 ? _p._scaleAt(_cx - _p._ppx) : 1
        shift: _p._magAmount > 0 ? _p._shiftAt(_cx - _p._ppx) : 0
        dividerShift: _p._magAmount > 0 && leadingDivider ? _p._shiftAt(restX + 2.5 - _p._ppx) : 0
        onHoveredChanged: _p._hover(tile, hovered)
        onActiveFocusChanged: _p._focus(tile, activeFocus)
        Keys.onPressed: event => _p._navKey(event, tile)
    }

    function _dividerBefore(i, pinnedFlags) {
        return i > 0 && i < pinnedFlags.length && !pinnedFlags[i] && pinnedFlags[i - 1] === true;
    }
    function _describe(name, running, windows, launching, attention) {
        const parts = [name];
        if (launching) parts.push(qsTr("starting"));
        else if (running) parts.push(qsTr("running"), windows === 1 ? qsTr("1 window") : qsTr("%1 windows").arg(windows));
        if (attention) parts.push(qsTr("needs attention"));
        return parts.join(", ");
    }
}
