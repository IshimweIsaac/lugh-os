// Quick panel: clock, calendar and controls in one compact glass panel that
// pops out of the panel's tray (ShellState.statusIsland) at the bottom-right,
// its bottom edge ShellState.panelReserved + 8 px above the screen bottom.
//
//   ControlCenter { anchors.fill: parent }    // frame maps it while `shown`
//
// Opens on ShellState.controlCenterOpen; ShellState.controlCenterPage
// ("wifi" | "bluetooth" | "sound" | "power") opens with that drawer already
// expanded. Esc backs out one step (power confirmation → edit mode → drawer)
// and then closes; a click outside closes.
//
// Sections, top to bottom (each hidden per ShellSettings):
//   header         QuickHeader: time, date, Customize, lock, power (session drawer)
//   calendar       quickShowCalendar: month calendar, folds to this week
//                  (saved in quickCalendarFolded)
//   quick settings TileSection: ShellSettings.quickToggles as two-column pill
//                  tiles (QuickToggles says what each is); Wi-Fi, Bluetooth and
//                  Power mode open their drawer. Edit mode: drag (or
//                  Shift+arrows) to reorder, ⊖ / Delete to remove, chips add.
//                  Every change assigns a new array to ShellSettings.quickToggles.
//   sliders        SliderSection (quickShowSliders): volume (→ sound drawer), brightness
//   media          MediaRow (quickShowMedia && a player)
//   notifications  NotificationSection (quickShowNotifications): the newest three
//
// Auto-fit (`fitLevel`): when the resting layout is taller than the screen
// minus ShellState.panelReserved and the margins, it tightens spacing and
// tiles, then folds the calendar, then shows fewer notifications — never
// touching the saved settings. Drawers and an expanded notification scroll.
// "Keep awake" is Services.session.idleInhibited / setIdleInhibit(on).
// Test: ui/shell/qml/tests/tst_quickpanel.qml.
//
// Keyboard: Tab walks header buttons → calendar → edit → tiles (one Tab stop;
// arrows move between tiles, Space toggles, Enter opens the drawer) → drawer
// → sliders → media → notifications. M mutes on the volume slider.
//
// Motion: PopSurface (scale towards the tray + fade, shape and content
// together; reduce motion = fade). Drawer bodies are created on first expand;
// nothing polls or animates at rest. The dark-mode tile cross-fades from a
// one-off snapshot of the panel (ThemeFade).
import QtQuick
import QtQuick.Window
import Lugh.UI
import Lugh.Shell
import "../notifications" as Notif

FocusScope {
    id: root

    // ---- surface contract ---------------------------------------------------
    readonly property bool open: ShellState.controlCenterOpen
    // Open, or still fading out: the frame keeps the layer mapped while true.
    readonly property bool shown: open || surface.shown
    readonly property bool wantsKeyboard: open
    // The glass panel itself (geometry, opacity) and where it rests.
    readonly property Item panelItem: surface.panel
    readonly property rect panelRect: surface.targetRect

    // ---- geometry -------------------------------------------------------------
    readonly property int panelWidth: 360
    readonly property int padding: 14
    property int edgeMargin: 10        // from the screen's right edge
    property int panelGap: 8           // above the bottom panel's reserved zone
    property int topMargin: Theme.space16
    readonly property int tileGap: Theme.space8
    readonly property int tileHeight: _tileH(fitLevel)
    readonly property real tileWidth: (body.width - tileGap) / 2
    readonly property color cardFill: Theme.dark ? Qt.rgba(1, 1, 1, 0.055) : Qt.rgba(1, 1, 1, 0.55)
    readonly property int cardHeight: 40       // a collapsed notification row
    readonly property int maxNotifications: 3

    // ---- auto-fit ---------------------------------------------------------------
    // Height the panel may take: from the top margin down to the bottom panel.
    readonly property real availableHeight: surface.restBottom - topMargin
    // The first level whose resting height fits (drawers and an expanded
    // notification are transient and scroll instead):
    //   0 as configured   1 tighter spacing, 44 px tiles   2 + calendar folded
    //   3/4/5 + only 2/1/0 notifications (the heading and "Show all" stay)
    // Never written to settings: the saved fold stays the user's.
    readonly property int fitLevel: {
        for (let l = 0; l < 5; ++l)
            if (_fitHeight(l) <= availableHeight) return l;
        return 5;
    }
    readonly property bool autoFold: fitLevel >= 2
    readonly property int sectionGap: fitLevel >= 1 ? Theme.space8 : Theme.space12
    readonly property int notificationLimit: _notifLimit(fitLevel)

    function _tileH(level) { return level >= 1 ? 44 : 48; }
    function _notifLimit(level) { return level >= 3 ? 5 - level : maxNotifications; }
    // Resting height of the panel at fit `level`, from level-independent parts.
    function _fitHeight(level) {
        const gap = level >= 1 ? Theme.space8 : Theme.space12;
        let h = 2 * padding + header.height + quick.restingHeight(_tileH(level)), sections = 2;
        if (ShellSettings.quickShowCalendar) {
            h += calendar.heightFor(ShellSettings.quickCalendarFolded || (level >= 2 && !calendarPeek));
            sections++;
        }
        if (ShellSettings.quickShowSliders) { h += sliders.restingHeight; sections++; }
        if (ShellSettings.quickShowMedia && Services.media.hasPlayer) { h += mediaRow.height; sections++; }
        if (ShellSettings.quickShowNotifications) { h += notifications.heightFor(_notifLimit(level)); sections++; }
        return h + (sections - 1) * gap;
    }
    // Calendar chevron: unfolding by hand while auto-folded only lasts this
    // opening; otherwise it flips the saved choice.
    function toggleCalendarFold() {
        if (calendarCollapsed) {
            ShellSettings.quickCalendarFolded = false;
            calendarPeek = true;
        } else if (autoFold && calendarPeek) {
            calendarPeek = false;
        } else {
            ShellSettings.quickCalendarFolded = true;
        }
    }

    // ---- state ------------------------------------------------------------------
    // Open drawer: "" | "wifi" | "bluetooth" | "power" | "sound" | "session".
    property string drawer: ""
    readonly property string page: drawer === "" ? "main" : drawer
    // Wi-Fi drawer: the network whose row is expanded and the one we last
    // tried to connect to (its error shows inline in its row).
    property string wifiExpandedSsid: ""
    property string wifiAttemptSsid: ""
    // Power menu: the action waiting for confirmation.
    property string sessionConfirm: ""
    // Tile edit mode.
    property bool editing: false
    // Calendar: the saved fold (ShellSettings.quickCalendarFolded), or folded
    // by the auto-fit unless unfolded by hand for this opening (`calendarPeek`).
    property bool calendarPeek: false
    readonly property bool calendarCollapsed: ShellSettings.quickCalendarFolded || (autoFold && !calendarPeek)
    property int openNid: -1

    readonly property var knownToggles: toggles.known
    // Configured tiles this machine can show, in order.
    readonly property var tileIds: {
        const out = [], src = ShellSettings.quickToggles || [];
        for (let i = 0; i < src.length; ++i) {
            const id = String(src[i]);
            if (knownToggles.indexOf(id) >= 0 && out.indexOf(id) < 0 && toggles.present(id)) out.push(id);
        }
        return out;
    }
    // What edit mode offers to add.
    readonly property var spareIds: knownToggles.filter(id => tileIds.indexOf(id) < 0 && toggles.present(id))
    // Roving Tab stop of the tile grid.
    property string tileFocus: ""
    readonly property string tileKey: tileIds.indexOf(tileFocus) >= 0 ? tileFocus : (tileIds.length > 0 ? tileIds[0] : "")
    // Drag reorder: index being dragged and where it would land.
    property int _dragFrom: -1
    property int _dragTo: -1

    focus: true
    Accessible.role: Accessible.Pane
    Accessible.name: qsTr("Quick settings")

    // ---- API ----------------------------------------------------------------------
    // Opens a drawer ("main" or "" closes it); the same one again closes it.
    // With `viaKeyboard`, focus moves into it with a visible ring.
    function openPage(name, viaKeyboard) {
        name = _valid(name);
        if (name === "") { back(viaKeyboard); return; }
        if (drawer === name && !viaKeyboard) { back(false); return; }
        _setDrawer(name, false);
        if (viaKeyboard)
            Qt.callLater(() => { if (root.drawer === name) root._drawerItem(name).focusFirst(true); });
    }
    function back(viaKeyboard) {
        if (drawer === "") return;
        const from = drawer;
        _setDrawer("", false);
        const o = from === "sound" ? sliders.soundChevron : from === "session" ? header.powerButton : _tileItem(_tileOf(from));
        if (o && viaKeyboard) o.forceActiveFocus(Qt.TabFocusReason);
        else if (!viaKeyboard) focusHome.forceActiveFocus();
    }
    function close() { ShellState.closeAll(); }
    // Keyboard focus (with ring) on the first control, e.g. opened by a shortcut.
    function focusFirst() {
        if (drawer !== "") { _drawerItem(drawer).focusFirst(true); return; }
        const t = _tileItem(tileKey);
        if (t) t.forceActiveFocus(Qt.TabFocusReason);
        else header.settingsButton.forceActiveFocus(Qt.TabFocusReason);
    }
    function showPowerModes() { openPage("power", false); }

    // ---- tiles --------------------------------------------------------------------
    QuickToggles { id: toggles; cc: root }
    // Label, icon, state and drawer of a tile.
    function tileMeta(id) { return toggles.meta(id); }
    function toggleTile(id) { toggles.toggle(id); }
    // Writes the visible order back, keeping configured tiles this machine
    // can't show (an unplugged adapter) at the end. Always a new array so
    // Settings persists it. `focusId` gets keyboard focus afterwards.
    function _commitTiles(ids, focusId) {
        const kept = (ShellSettings.quickToggles || []).map(String)
            .filter(id => ids.indexOf(id) < 0 && knownToggles.indexOf(id) >= 0 && !toggles.present(id));
        ShellSettings.quickToggles = ids.concat(kept);
        if (focusId) {
            const t = _tileItem(focusId);
            if (t) t.forceActiveFocus(Qt.TabFocusReason);
        }
    }
    // Deferred: the tiles are rebuilt, and the caller may be one of them.
    function moveTile(id, to, keepFocus) {
        Qt.callLater(() => {
            const ids = root.tileIds.slice(), from = ids.indexOf(id);
            to = Math.max(0, Math.min(ids.length - 1, to));
            if (from < 0 || from === to) return;
            ids.splice(to, 0, ids.splice(from, 1)[0]);
            root._commitTiles(ids, keepFocus ? id : "");
        });
    }
    function removeTile(id) {
        Qt.callLater(() => {
            const ids = root.tileIds.slice(), i = ids.indexOf(id);
            if (i < 0) return;
            ids.splice(i, 1);
            root._commitTiles(ids, ids.length > 0 ? ids[Math.min(i, ids.length - 1)] : "");
            if (ids.length === 0) quick.doneButton.forceActiveFocus(Qt.TabFocusReason);
        });
    }
    function addTile(id) {
        if (tileIds.indexOf(id) >= 0) return;
        _commitTiles(tileIds.concat([id]), "");
    }
    function setEditing(on) {
        editing = on;
        if (on && drawer !== "" && drawer !== "sound" && drawer !== "session") _setDrawer("", false);
    }
    // Where tile `i` is drawn while another one is being dragged.
    function _slotOf(i) {
        const f = _dragFrom, t = _dragTo;
        if (f < 0 || f === t) return i;
        if (i === f) return t;
        if (f < t && i > f && i <= t) return i - 1;
        if (f > t && i >= t && i < f) return i + 1;
        return i;
    }
    function _tileX(slot) { return (slot % 2) * (tileWidth + tileGap); }
    function _tileY(slot) { return Math.floor(slot / 2) * (tileHeight + tileGap); }
    function _tileItem(id) {
        const i = tileIds.indexOf(id);
        return i >= 0 ? quick.tiles.itemAt(i) : null;
    }
    function _tileOf(drawerName) {
        return drawerName === "power" ? "powerprofile" : drawerName;
    }
    function _navigate(fromIndex, dx, dy) {
        const n = tileIds.length;
        let j = dx !== 0 ? fromIndex + dx : fromIndex + dy * 2;
        if (j < 0 || j >= n) return;
        const t = quick.tiles.itemAt(j);
        if (t) t.forceActiveFocus(Qt.TabFocusReason);
    }

    // Switches the theme and cross-fades the panel from a snapshot.
    function setDarkAnimated(on) { themeFade.setDark(on); }

    // ---- private ------------------------------------------------------------------------
    // Scrolls a focused control of the panel into view (a drawer can make the
    // panel taller than the screen).
    function _reveal(item) {
        let p = item;
        while (p && p !== body) p = p.parent;
        if (!p || !flick.interactive) return;
        const y = item.mapToItem(flick.contentItem, 0, 0).y;
        if (y < flick.contentY + root.padding)
            flick.contentY = Math.max(0, y - root.padding);
        else if (y + item.height > flick.contentY + flick.height - root.padding)
            flick.contentY = Math.min(flick.contentHeight - flick.height, y + item.height - flick.height + root.padding);
    }
    Connections {
        target: root.Window.window
        enabled: root.open
        function onActiveFocusItemChanged() { root._reveal(root.Window.window.activeFocusItem); }
    }
    function _drawerItem(name) {
        return name === "wifi" ? quick.wifiDrawer : name === "bluetooth" ? quick.bluetoothDrawer
             : name === "power" ? quick.powerDrawer : name === "sound" ? sliders.soundDrawer : sessionDrawer;
    }
    function _valid(name) {
        if (name === "sound" || name === "session") return name;
        if (name === "wifi" || name === "bluetooth" || name === "power")
            return toggles.present(_tileOf(name)) ? name : "";
        return "";
    }
    // `instant`: no spring (the panel is closed, or is about to open at its
    // final size). Drawer's private `_ready` gates both of its Behaviors.
    function _setDrawer(name, instant) {
        const all = [quick.wifiDrawer, quick.bluetoothDrawer, quick.powerDrawer, sliders.soundDrawer, sessionDrawer];
        if (instant) for (const d of all) d._ready = false;
        if (name !== "session") sessionConfirm = "";
        if (name !== "wifi") wifiExpandedSsid = "";
        drawer = name;
        if (instant) for (const d of all) d._ready = true;
    }
    function _enter() {
        const fresh = !surface.shown;
        if (fresh) _reset();
        notifications.refresh();
        const p = _valid(ShellState.controlCenterPage);
        if (p !== "" || !fresh) _setDrawer(p, fresh);
    }
    function _reset() {
        _setDrawer("", true);
        editing = false;
        openNid = -1;
        calendarPeek = false;
        _dragFrom = -1;
        _dragTo = -1;
        calendar.reset();
        flick.contentY = 0;
        focusHome.focus = true;     // the next open starts at the top, not where focus was left
    }

    onOpenChanged: if (open) _enter()
    Component.onCompleted: if (open) _enter()

    Connections {
        target: surface
        function onShownChanged() { if (!surface.shown) root._reset(); }
    }
    // A tile whose drawer is open went away (adapter unplugged): close it.
    onTileIdsChanged: if (drawer !== "" && _valid(drawer) === "") _setDrawer("", false)

    Keys.onEscapePressed: event => {
        if (sessionConfirm !== "") sessionConfirm = "";
        else if (editing) setEditing(false);
        else if (drawer !== "") back(true);
        else close();
        event.accepted = true;
    }

    // Holds the focus when no control does; Tab from here enters the panel.
    Item { id: focusHome; focus: true }

    // ---- outside click closes ---------------------------------------------------------------
    MouseArea {
        anchors.fill: parent
        enabled: root.open
        acceptedButtons: Qt.AllButtons
        onPressed: root.close()
    }

    // ---- panel ----------------------------------------------------------------------------------
    PopSurface {
        id: surface

        readonly property rect island: ShellState.statusIsland
        readonly property real restBottom: root.height - ShellState.panelReserved - root.panelGap

        anchors.fill: parent
        open: root.open
        origin: Qt.point(island.x + island.width / 2, island.y)
        radius: Theme.radiusXl
        targetRect: {
            const h = Math.min(body.implicitHeight + 2 * root.padding, Math.max(200, restBottom - root.topMargin));
            const want = island.width > 0 ? island.x + island.width - root.panelWidth
                                          : root.width - root.edgeMargin - root.panelWidth;
            const x = Math.max(root.edgeMargin, Math.min(root.width - root.edgeMargin - root.panelWidth, want));
            return Qt.rect(Math.round(x), Math.round(restBottom - h), root.panelWidth, Math.round(h));
        }

        Flickable {
            id: flick
            anchors.fill: parent
            contentWidth: width
            contentHeight: body.implicitHeight + 2 * root.padding
            interactive: contentHeight > height + 0.5
            clip: interactive
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: body
                x: root.padding
                y: root.padding
                width: root.panelWidth - 2 * root.padding
                spacing: root.sectionGap

                Column {
                    width: parent.width

                    QuickHeader { id: header; cc: root; width: parent.width }
                    SessionDrawer { id: sessionDrawer; cc: root; width: parent.width }
                }
                // ---- calendar --------------------------------------------------------------------
                Notif.MonthCalendar {
                    id: calendar
                    visible: ShellSettings.quickShowCalendar
                    width: parent.width
                    fill: root.cardFill
                    pad: 6
                    cellHeight: 26
                    collapsible: true
                    collapsed: root.calendarCollapsed
                    animate: surface.settled
                    onFoldToggled: root.toggleCalendarFold()
                }

                TileSection { id: quick; cc: root; width: parent.width }
                SliderSection { id: sliders; cc: root; width: parent.width; visible: ShellSettings.quickShowSliders }
                MediaRow {
                    id: mediaRow
                    visible: ShellSettings.quickShowMedia && Services.media.hasPlayer
                    width: parent.width
                    color: root.cardFill
                }
                NotificationSection {
                    id: notifications
                    cc: root
                    visible: ShellSettings.quickShowNotifications
                    width: parent.width
                }
            }
        }
    }

    ThemeFade { id: themeFade; pop: surface }
}
