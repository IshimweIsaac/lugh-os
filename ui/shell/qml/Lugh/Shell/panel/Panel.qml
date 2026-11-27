// Lugh-mode bottom Panel: the only bar of the desktop. One glass pill
// floating a few px above the bottom edge (ShellSettings.panelFloating), or an
// edge-to-edge strip.
//
//   left    start button (Lugh mark → Lugh menu; right click → Customize),
//           search (→ launcher, optional), workspace grid (→ overview, wheel
//           switches workspace)
//   middle  pinned + running apps (Services.apps.dock) and the Trash, centered
//           on the screen or right after the left group
//           (ShellSettings.panelAlignment); optional dock-style magnify
//   right   the tray: status icons + clock in one button (→ quick panel), the
//           notification dot, and the OSD (Tray.qml)
//
// Surface contract: the frame anchors this item to the bottom edge, full
// screen width, `implicitHeight` tall. Everything above the pill is
// transparent headroom for the hover label, the context menu and the
// launch-failure toast. The frame reads:
//   exclusiveZone  px to reserve at the bottom (0 when autohide)
//   inputRect      the part of the surface that takes pointer input, in this
//                  item's coordinates: the pill down to the screen edge (and
//                  the room magnify grows into), united with the toast; a 4 px
//                  strip at the edge while auto-hidden; the whole surface
//                  while a menu is open. Built from resting geometry, so it
//                  does not change while the pointer moves.
//   inputRects     the same as a list of rects (tighter: the magnify room
//                  only over the apps); the frame prefers it
//   menuOpen       a context menu is open (keyboard on demand while true)
//   keyboardMode   the panel holds the keyboard (Super+B): the frame makes
//                  its window keyboard-exclusive and activates it while true
//   wantsKeyboard  keyboardMode || menuOpen
//   screenHeight   set by the frame to the output's height, so the rects
//                  published to ShellState are in output-local coordinates
//                  (each overlay window covers its own output; default: this
//                  item's window, right for the preview and demos)
//   publish        true only on the active output (Services.wm.activeOutput,
//                  primary when unknown): that panel feeds ShellState and
//                  answers ShellState.focusPanelRequested
// and may call focusPanel() from a keyboard shortcut.
//
// ShellState: logoIsland = start button, centerIsland = clock, statusIsland =
// tray, panelRect = the resting pill, panelReserved = the room the panel
// takes at the bottom when shown (barHeight + bottomMargin, also while
// auto-hidden: overlays reveal the panel, so they must stand above it);
// overlays open just above them.
//
// Input: apps: click activates (focus or launch), middle click opens a new
// window, right click (or Menu / Shift+F10) opens the context menu. Right
// click on the empty panel opens the panel menu. Keyboard (Super+B, or Tab
// in the preview): the start button takes focus; Left/Right/Home/End and
// Tab/Shift+Tab move across every item, Enter/Space activate, Menu /
// Shift+F10 open the context menu, PageUp/PageDown on the workspace grid
// switch workspace, Esc gives the keyboard back to the previous window.
//
// Magnify is a lens, not a layout (ported from the old dock): tiles keep
// their slots and bind scale and sideways shift to one pointer x through two
// closed-form functions; one `_magAmount` spring eases it in and out.
//
// Parts: PanelLeft, PanelApps (apps + Trash, DockItem tiles), Tray, PanelLabel
// (hover label), PanelMenu (context menus), PanelKeys (keyboard), PanelIslands
// (ShellState geometry), DockToast; geom.js (rects, magnify lens).
import QtQuick
import QtQuick.Window
import Lugh.UI
import Lugh.Shell
import "../dock"
import "geom.js" as Geom

FocusScope {
    id: root

    // ---- public -------------------------------------------------------------
    property bool autohide: ShellSettings.panelAutohide
    property bool magnify: ShellSettings.panelMagnify
    property bool floating: ShellSettings.panelFloating
    property string alignment: ShellSettings.panelAlignment
    // True while a window overlaps the panel area (auto-hide only hides then).
    property bool overlapped: Services.wm.dockOverlapped !== undefined ? Services.wm.dockOverlapped : true
    property real screenHeight: Window.window ? Window.window.height : height
    property bool publish: true
    // The panel holds the keyboard (focusPanel()); cleared by Esc, by
    // activating an item and when an overlay opens or the window loses focus.
    property bool keyboardMode: false
    readonly property bool wantsKeyboard: keyboardMode || menuOpen

    readonly property int barHeight: Math.max(36, Math.min(72, ShellSettings.panelHeight))
    readonly property int bottomMargin: floating ? Theme.space8 : 0
    readonly property int sideMargin: floating ? Theme.space8 : 0
    readonly property int headroom: 240
    readonly property int exclusiveZone: autohide ? 0 : barHeight + bottomMargin
    readonly property bool menuOpen: menu.opened
    readonly property rect inputRect: {
        if (menuOpen) return Qt.rect(0, 0, width, height);
        let r = _revealed ? Qt.rect(_pillX, _pillRestY - _topRoom, _pillW, height - _pillRestY + _topRoom)
                          : Qt.rect(0, height - _edgeStrip, width, _edgeStrip);
        if (toast.visible) r = Geom.union(r, _toastRect);
        return r;
    }
    readonly property var inputRects: {
        if (menuOpen) return [Qt.rect(0, 0, width, height)];
        if (!_revealed) return [Qt.rect(0, height - _edgeStrip, width, _edgeStrip)];
        const out = [Qt.rect(_pillX, _pillRestY, _pillW, height - _pillRestY)];
        if (_topRoom > 0) out.push(Qt.rect(_pillX + apps.x - _sideGrow, _pillRestY - _topRoom, apps.width + 2 * _sideGrow, _topRoom));
        if (toast.visible) out.push(_toastRect);
        return out;
    }

    // Keyboard entry point (Super+B → ShellState.focusPanelRequested): take
    // the keyboard and focus the first item (the start button).
    function focusPanel() {
        keyboardMode = true;
        _hadFocus = false;
        _focusNav(0);
    }
    // Esc / activation: give the keyboard back (the compositor refocuses the
    // previous window once the frame drops keyboard interactivity).
    function releaseKeyboard() {
        keyboardMode = false;
        _hadFocus = false;
        if (_focusTile || activeFocus) focusSink.forceActiveFocus();
    }
    // Shows the inline "<App> couldn't start" toast (also wired to
    // Services.apps.launchFailed).
    function showLaunchError(appId, message) {
        toast.show(Services.apps.nameFor(appId), message);
    }

    // ---- private / debug ----------------------------------------------------
    // Force a tile's hover label or open a tile's menu, for demos and
    // screenshots. Index = position in the app list; app count = the Trash.
    property int _debugHoverIndex: -1
    property int _debugMenuIndex: -1
    // Pretend the pointer rests over the panel at this x (root coords). -1 = off.
    property real _debugPointerX: -1

    readonly property var _model: Services.apps.dock
    readonly property real _magCap: 1.45
    readonly property int _pad: floating ? Theme.space8 : Theme.space8 - 2   // pill ends
    readonly property int _gap: Theme.space12                                // between groups
    readonly property int _spacing: Theme.space8 - 2                         // between tiles
    readonly property int _dividerSlot: 9
    readonly property int _edgeStrip: 4
    readonly property int _labelHeight: 24
    readonly property int _btnH: barHeight - 2 * Math.max(Theme.space4, Math.round(barHeight * 0.125))

    readonly property real _pillX: sideMargin
    readonly property real _pillW: Math.max(0, width - 2 * sideMargin)
    readonly property real _pillRestY: height - bottomMargin - barHeight

    // App list geometry. Icons shrink (to 20) before the list scrolls.
    readonly property int _cfgSize: Math.max(16, Math.min(barHeight - 12, ShellSettings.panelIconSize))
    readonly property int _n: _model.count
    readonly property real _appsAvail: Math.max(0, _pillW - 2 * _pad - leftRow.width - tray.restingWidth - 2 * _gap)
    readonly property int _size: Math.max(20, Math.min(_cfgSize,
        Math.floor((_appsAvail - _n * _spacing - (_dividers + 1) * _dividerSlot) / (_n + 1))))
    readonly property int _tilePad: Math.max(2, Math.min(Math.floor((barHeight - _size) / 2), barHeight - _size - 8))
    readonly property bool _magnify: magnify && !Theme.reduceMotion
    // The lens pushes the outer tiles out by up to _sideGrow on each side.
    // Bounded by the free room between the app group and its neighbours
    // (start/workspaces on the left, the tray on the right), so with many
    // apps the magnification shrinks instead of covering them:
    //   _sideGrow = (m − 1) · size / (size + spacing) / 2 · range  ≤  room
    readonly property real _sideRoom: {
        const leftEdge = leftRow.width > 0 ? _pad + leftRow.width + Theme.space4 : 0;
        const rightEdge = _pillW - _pad - tray.restingWidth - Theme.space4;
        return Math.max(0, Math.min(_appsXTarget - leftEdge, rightEdge - _appsXTarget - _appsWTarget));
    }
    readonly property real _maxMag: !_magnify ? 1
        : Math.max(1, Math.min(_magCap, 1 + 2 * _sideRoom * (_size + _spacing) / (_size * 2.2 * _size)))
    readonly property int _topRoom: _magnify ? Math.ceil(_cfgSize * (_maxMag - 1)) + 2 : 0
    readonly property int _sideGrow: _magnify ? Math.ceil((_maxMag - 1) * _size / (_size + _spacing) * _range / 2) : 0
    readonly property real _listContentW: _n * _size + Math.max(0, _n - 1) * _spacing + _dividers * _dividerSlot
    readonly property real _tailW: (_n > 0 ? _spacing + _dividerSlot : 0) + _size
    readonly property real _listMaxW: Math.max(0, _appsAvail - _tailW)
    readonly property bool _overflow: _listContentW > _listMaxW + 0.5
    readonly property real _listWTarget: Math.min(_listContentW, _listMaxW)
    readonly property real _appsWTarget: _listWTarget + _tailW
    // Where the app group sits in the pill: centered on the screen, kept
    // clear of the left group and the tray.
    readonly property real _appsMinX: _pad + leftRow.width + (leftRow.width > 0 ? _gap : 0)
    readonly property real _appsMaxX: _pillW - _pad - tray.restingWidth - _gap - _appsWTarget
    readonly property real _appsXTarget: alignment === "left" ? _appsMinX
        : Math.round(Math.max(_appsMinX, Math.min(_appsMaxX, width / 2 - _pillX - _appsWTarget / 2)))
    // The app group's width follows the list through the liquid spring.
    property real _listW: _listWTarget
    Behavior on _listW {
        enabled: root._ready && !Theme.reduceMotion
        LiquidSpring { epsilon: Theme.springEpsilon }
    }

    implicitHeight: headroom + barHeight + bottomMargin

    Accessible.role: Accessible.ToolBar
    Accessible.name: qsTr("Panel")

    on_DebugMenuIndexChanged: if (_debugMenuIndex >= 0) _debugMenuTimer.restart()
    // Animations start after the first layout, so nothing grows in from
    // nothing when the shell starts.
    property bool _ready: false
    Component.onCompleted: {
        _rebuild();
        Qt.callLater(() => root._ready = true);
        if (_debugMenuIndex >= 0) _debugMenuTimer.restart();
    }
    Timer { id: _debugMenuTimer; interval: 50; onTriggered: root._openMenu(root._debugMenuIndex) }

    Connections {
        target: Services.apps
        function onLaunchFailed(appId, message) { root.showLaunchError(appId, message); }
    }
    Connections {
        target: ShellState
        function onFocusPanelRequested() { if (root.publish) root.focusPanel(); }
        // An overlay takes the keyboard itself.
        function onAnyOverlayOpenChanged() { if (ShellState.anyOverlayOpen && root.keyboardMode) root.releaseKeyboard(); }
    }
    // Keyboard mode ends when the panel loses focus after having had it
    // (the user clicked a window, another surface took the keyboard).
    property bool _hadFocus: false
    onActiveFocusChanged: {
        if (!keyboardMode) return;
        if (activeFocus) _hadFocus = true;
        else if (_hadFocus) Qt.callLater(() => { if (!root.activeFocus && root._hadFocus) root.releaseKeyboard(); });
    }
    // Takes focus from the items when the keyboard is given back.
    Item { id: focusSink; objectName: "focusSink"; Accessible.ignored: true }
    // On Hyprland the window is activated only after keyboard mode asked
    // for it: focus the item again then, as a Tab focus (focus ring shows).
    Connections {
        target: root.Window.window
        ignoreUnknownSignals: true
        function onActiveChanged() {
            if (!root.keyboardMode || !root.Window.window.active) return;
            const i = root._navItems().indexOf(root._focusTile);
            root._focusNav(i >= 0 ? i : 0);
        }
    }

    // ---- ShellState: geometry in screen coordinates ---------------------------
    PanelIslands {
        panel: root
        pillItem: pill
        startItem: leftRow.startBtn
        trayItem: tray
        publish: root.publish
    }

    // ---- model bookkeeping (only when the model changes) --------------------
    // _pinned[i]: is tile i pinned (for the pinned | running hairline).
    property var _pinned: []
    property int _dividers: 0
    Connections {
        target: root._model
        function onCountChanged() { root._rebuild(); }
        function onDataChanged() { root._rebuild(); }
        function onRowsMoved() { root._rebuild(); }
    }
    function _rebuild() {
        const n = _model.count;
        const pinned = [];
        let dividers = 0, menuAt = -1;
        for (let i = 0; i < n; ++i) {
            const d = _model.get(i);
            pinned.push(d.pinned);
            if (i > 0 && !d.pinned && pinned[i - 1]) ++dividers;
            if (d.appId === menu.appId) menuAt = i;
        }
        _pinned = pinned;
        _dividers = dividers;
        // The model changed under an open app menu: follow the app.
        menu.follow(menuAt, n);
    }

    // ---- pointer / reveal (auto-hide) ---------------------------------------
    HoverHandler { id: hover }
    readonly property point _pointer: _debugPointerX >= 0 ? Qt.point(_debugPointerX, _pillRestY + barHeight / 2) : hover.point.position
    readonly property rect _pillHitRect: Qt.rect(_pillX, _pillRestY - _topRoom, _pillW, height - _pillRestY + _topRoom)
    readonly property bool _pointerInPanel: _debugPointerX >= 0 || hover.hovered && (_revealed
        ? Geom.contains(_pillHitRect, _pointer) : _pointer.y >= height - _edgeStrip)
    property bool _hold: false
    // Deferred: _hold changes _revealed, which changes this hit test.
    on_PointerInPanelChanged: {
        Qt.callLater(_syncHold);
        // The Trash state is only looked at when the user comes to the panel.
        if (_pointerInPanel) Services._call("trash.refresh", []);
    }
    function _syncHold() { if (_pointerInPanel) { _hold = true; _hideTimer.stop(); } else _hideTimer.restart(); }
    Component.onDestruction: _hideTimer.stop()
    Timer { id: _hideTimer; interval: 600; onTriggered: root._hold = false }
    readonly property bool _revealed: !autohide || !overlapped || _hold || menuOpen || keyboardMode || _focusTile !== null
                                      || toast.shown || ShellState.anyOverlayOpen
                                      || _debugHoverIndex >= 0 || _debugMenuIndex >= 0
    // Hidden: the pill slides below the edge (liquid); reduce motion fades.
    property real _slide: _revealed || Theme.reduceMotion ? 0 : barHeight + bottomMargin + 24
    Behavior on _slide {
        enabled: root._ready && !Theme.reduceMotion
        LiquidSpring { epsilon: Theme.springEpsilon }
    }

    // ---- magnify (a lens around the pointer) --------------------------------
    readonly property bool _magOn: _magnify && _pointerInPanel && _revealed && !menuOpen
    property real _magAmount: _magOn ? 1 : 0
    Behavior on _magAmount { LiquidSpring { epsilon: 0.002 } }
    // The last pointer x over the panel, in pill coordinates; kept when the
    // pointer leaves, so the wave eases out where it was.
    property real _px: 0
    Binding {
        target: root; property: "_px"; value: root._pointer.x
        when: root._pointerInPanel
        restoreMode: Binding.RestoreNone
    }
    readonly property real _ppx: _px - pill.x
    readonly property real _range: 2.2 * _size
    function _scaleAt(d) { return Geom.scaleAt(d, _range, _maxMag, _magAmount); }
    function _shiftAt(d) { return Geom.shiftAt(d, _range, (_maxMag - 1) * _magAmount * _size / (_size + _spacing) / 2); }

    // ---- hover label --------------------------------------------------------
    property Item _hoverTile: null
    property Item _focusTile: null
    function _hover(t, on) { if (on) _hoverTile = t; else if (_hoverTile === t) _hoverTile = null; }
    function _focus(t, on) { if (on) _focusTile = t; else if (_focusTile === t) _focusTile = null; }
    function _tileGone(t) { _hover(t, false); _focus(t, false); }
    readonly property Item _labelTile: _debugHoverIndex >= 0 ? (_ready && apps.list.count >= 0 && apps.list.contentWidth >= 0 ? _tileAt(_debugHoverIndex) : null)
                                                             : (_hoverTile || _focusTile)
    // Resting centre x of an item, in root coordinates.
    function _centerOf(t) {
        if (!t) return 0;
        return t.mapToItem(pill, t.centerX, 0).x + _pillX;
    }
    PanelLabel {
        id: label
        y: root._pillRestY - root._topRoom - Theme.space8 - height
        height: root._labelHeight
        tile: root._labelTile
        hoverTile: root._hoverTile
        forced: root._debugHoverIndex >= 0
        suppressed: root.menuOpen || !root._revealed
    }
    // Kept while no item is labelled, so the label fades out where it was.
    Binding {
        target: label; property: "tileCx"
        value: { apps.list.contentX; apps.x; root._listW; root.width; return root._centerOf(root._labelTile); }
        when: root._labelTile !== null
        restoreMode: Binding.RestoreNone
    }


    // ---- toast --------------------------------------------------------------
    readonly property rect _toastRect: Qt.rect(toast.x, toast.y, toast.width, toast.height)
    DockToast {
        id: toast
        x: Math.round((root.width - width) / 2)
        y: Math.round(root._pillRestY - root._topRoom - Theme.space8 - root._labelHeight - Theme.space8 - height)
    }

    // ---- the pill -----------------------------------------------------------
    Item {
        id: pill
        x: root._pillX
        y: root._pillRestY + root._slide
        width: root._pillW
        height: root.barHeight
        opacity: root._revealed || !Theme.reduceMotion ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.durReduced } }

        GlassPanel {
            anchors.fill: parent
            radius: root.floating ? height / 2 : 0
            elevation: root.floating ? "menu" : "none"
        }

        // Right click on the empty panel: the panel menu. Under every item,
        // so the items' own clicks win.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.RightButton
            onClicked: event => root._openPanelMenu(event.x)
        }

        PanelLeft {
            id: leftRow
            panel: root
            btnH: root._btnH
            floating: root.floating
            x: root._pad
            anchors.verticalCenter: parent.verticalCenter
        }
        PanelApps {
            id: apps
            panel: root
            height: parent.height
        }


        // ---- right: the tray --------------------------------------------------------
        Tray {
            id: tray
            objectName: "tray"
            x: parent.width - root._pad - width
            anchors.verticalCenter: parent.verticalCenter
            height: root._btnH
            radius: root.floating ? height / 2 : Theme.radiusMd
            onContextRequested: ShellState.openCustomize("clock")
            onHoveredChanged: root._hover(tray, hovered)
            onActiveFocusChanged: root._focus(tray, activeFocus)
            Keys.onPressed: event => root._navKey(event, tray)
        }
    }

    // ---- keyboard -----------------------------------------------------------
    function _tileAt(i) { return i === apps.list.count ? apps.trash : apps.list.itemAtIndex(i); }
    function _navItems() { return keys.items(); }
    function _focusNav(i) { keys.focus(i); }
    function _navKey(event, item) { keys.handle(event, item); }
    PanelKeys {
        id: keys
        panel: root
        leftGroup: leftRow
        appsItem: apps
        trayItem: tray
    }

    function _openTrash() {
        if (Services.trash !== undefined) Services.trash.open();
        else console.info("[panel] Services.trash missing; open Trash");
    }

    // ---- context menus -------------------------------------------------------
    readonly property alias _menu: menu
    function _openMenu(i) { menu.openFor(i); }
    // The panel's own menu (right click on empty space), at pill x `px`.
    function _openPanelMenu(px) { menu.openPanel(px); }
    PanelMenu {
        id: menu
        panel: root
        anchors.fill: parent
    }
}
