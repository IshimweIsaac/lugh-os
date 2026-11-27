// Workspace overview (Super+Tab), in the spirit of KDE Plasma's overview: the
// desktop dims and blurs, and the workspace grid (ShellSettings.workspaceRows
// × workspaceCols, row by row: 1 2 / 3 4) appears as miniature screens with
// their windows drawn as tiles.
//
//   Overview { anchors.fill: parent }   // frame maps it while `shown`
//
// Surface contract: `shown` (open, or its close animation still running) and
// `wantsKeyboard` (open). Opens on ShellState.overviewOpen
// (Services.shell.showOverview() toggles it: the compositor's Super+Tab).
//
// Interaction:
//   arrows / Tab      move the selection in the grid (wraps with
//                     ShellSettings.workspaceWrap)
//   Enter / Space     switch to the selected workspace and close
//   1–9               switch to that workspace and close (when not searching)
//   typing            filters windows by title / app; Enter then activates
//                     the first match; Esc clears the search, then closes
//   click a card      switch to it; click a window: activate it
//   drag a window     onto another card: Services.wm.moveToWorkspace
//   hover a window    shows its close button
//   click outside     close
//
// Workspaces: the backend (Services.wm.workspaces) does not know the grid
// size, so the grid's workspaces are synthesised here (1 … rows × cols), with
// names from Services.wm.workspaces when it has them. With
// ShellSettings.overviewShowEmpty off, only occupied workspaces and the active
// one are shown, flowed into at most `workspaceCols` columns.
// Workspaces past the grid that hold windows or are active (opened by an app
// or a script, or left over after the grid shrank) get smaller cards in an
// "Other workspaces" strip under the grid, with the same interactions: no
// window is ever left out. Arrows move between the grid and the strip.
//
// Window tiles use the toplevel geometry roles (x, y, width, height relative
// to their monitor; monitorWidth / monitorHeight); windows without geometry
// are auto-arranged in a grid inside the card.
//
// Motion: the backdrop fades; cards fade and scale from 0.96, the active card
// zooms out of the screen (220 ms in, 180 ms out). Theme.reduceMotion: fade
// only. Everything is laid out before the first frame: the window list is
// rebuilt synchronously on open, and the card lists (gridIds, otherIds) are
// only reassigned when their contents change, so opening never re-creates the
// cards (whose wallpapers load asynchronously). Nothing animates at rest.
//
// Parts: OverviewCard (a workspace) > OverviewWindow (a window tile);
// OverviewBackdrop, OverviewHints, OverviewGhost (drag tile); nav.js (arrows),
// windows.js (window index, search).
import QtQuick
import Lugh.UI
import Lugh.Shell
import "nav.js" as Nav
import "windows.js" as Win

FocusScope {
    id: root

    // ---- surface contract -------------------------------------------------------
    readonly property bool open: ShellState.overviewOpen
    readonly property bool shown: open || reveal > 0
    readonly property bool wantsKeyboard: open

    // Previews: load the wallpaper art from the repo (no lugh-branding).
    property bool previewArt: false

    // ---- state ------------------------------------------------------------------------
    // 0 = closed, 1 = open; drives every enter/exit property.
    property real reveal: 0
    // Workspace id under the keyboard selection.
    property int selected: Services.wm.activeWorkspace
    // Filter text (lower-cased for matching in `_matches`).
    property alias query: field.text
    readonly property string _q: query.trim().toLowerCase()
    // Rebuilt from Services.wm.toplevels: { wsId: [window, …] }.
    property var windowsByWs: ({})
    // Drag of a window tile.
    property var dragWin: null          // the window row being dragged
    property int dropWs: 0              // card under the pointer while dragging

    // ---- grid ---------------------------------------------------------------------------
    readonly property int gridRows: Math.max(1, ShellSettings.workspaceRows)
    readonly property int gridCols: Math.max(1, ShellSettings.workspaceCols)
    readonly property int gridCount: gridRows * gridCols
    // Workspace ids of the grid's cards, in grid order, and of the strip's
    // (past the grid), ascending. Assigned from the wanted lists below only
    // when they differ, so the Repeaters keep their cards.
    property var gridIds: []
    property var otherIds: []
    readonly property var _gridWanted: {
        const out = [];
        const by = windowsByWs, act = Services.wm.activeWorkspace;
        for (let id = 1; id <= gridCount; ++id)
            if (ShellSettings.overviewShowEmpty || id === act || (by[id] && by[id].length > 0))
                out.push(id);
        return out;
    }
    readonly property var _otherWanted: {
        const out = [];
        const by = windowsByWs, act = Services.wm.activeWorkspace;
        for (const k in by) {
            const id = Number(k);
            if (id > gridCount && by[k].length > 0) out.push(id);
        }
        if (act > gridCount && out.indexOf(act) < 0) out.push(act);
        return out.sort((a, b) => a - b);
    }
    function _syncCells() {
        if (_gridWanted.join() !== gridIds.join()) gridIds = _gridWanted;
        if (_otherWanted.join() !== otherIds.join()) otherIds = _otherWanted;
    }
    on_GridWantedChanged: _syncCells()
    on_OtherWantedChanged: _syncCells()
    // Every card's workspace id: the grid's, then the strip's (index order of
    // cellRect()).
    readonly property var cells: gridIds.concat(otherIds)
    readonly property int gridN: gridIds.length
    readonly property int cols: ShellSettings.overviewShowEmpty ? gridCols : Math.max(1, Math.min(gridCols, gridN))
    readonly property int rows: gridN > 0 ? Math.ceil(gridN / cols) : 0

    // Layout (px).
    readonly property int sideMargin: width < 1000 ? Theme.space32 : Theme.space64
    readonly property int headerHeight: Theme.space24 + 40 + Theme.space24
    readonly property int footerHeight: ShellState.panelReserved + Theme.space16 + 20 + Theme.space16
    readonly property int gapX: Theme.space32
    readonly property int gapY: Theme.space16
    readonly property int labelHeight: 36
    readonly property real screenAspect: width > 0 && height > 0 ? width / height : 16 / 9
    readonly property real availHeight: height - headerHeight - footerHeight

    // "Other workspaces" strip: one row of small cards, shrunk to fit the width.
    readonly property int stripTitleHeight: 28
    readonly property int stripGap: Theme.space16
    readonly property real stripCardWidth: {
        const n = otherIds.length;
        if (n === 0) return 0;
        const want = Math.round(Math.max(54, Math.min(120, height * 0.1))) * screenAspect;
        return Math.max(48, Math.min(want, (width - 2 * sideMargin - (n - 1) * stripGap) / n));
    }
    readonly property real stripCardHeight: stripCardWidth / screenAspect
    readonly property real stripHeight: otherIds.length === 0 ? 0
        : (gridN > 0 ? Theme.space24 : 0) + stripTitleHeight + stripCardHeight + labelHeight

    readonly property real cardWidth: {
        const r = Math.max(1, rows);
        const availW = width - 2 * sideMargin - (cols - 1) * gapX;
        const availH = availHeight - stripHeight - (r - 1) * gapY - r * labelHeight;
        return Math.max(64, Math.min(availW / cols, (availH / r) * screenAspect));
    }
    readonly property real cardHeight: cardWidth / screenAspect
    readonly property real gridWidth: rows > 0 ? cols * cardWidth + (cols - 1) * gapX : 0
    readonly property real gridHeight: rows > 0 ? rows * (cardHeight + labelHeight) + (rows - 1) * gapY : 0
    readonly property real gridX: Math.round((width - gridWidth) / 2)
    // Grid and strip are centred together in the space between header and footer.
    readonly property real gridY: Math.round(headerHeight + Math.max(0, (availHeight - gridHeight - stripHeight) / 2))
    readonly property real stripY: gridY + gridHeight + (gridN > 0 ? Theme.space24 : 0)
    readonly property real stripCardsY: stripY + stripTitleHeight
    readonly property real stripX: {
        const n = otherIds.length;
        return Math.round((width - (n * stripCardWidth + Math.max(0, n - 1) * stripGap)) / 2);
    }

    // The miniature screen of card `index` in `cells` order.
    function cellRect(index) {
        if (index >= gridN) {
            const j = index - gridN;
            return Qt.rect(stripX + j * (stripCardWidth + stripGap), stripCardsY, stripCardWidth, stripCardHeight);
        }
        const r = Math.floor(index / cols), c = index % cols;
        return Qt.rect(gridX + c * (cardWidth + gapX), gridY + r * (cardHeight + labelHeight + gapY),
                       cardWidth, cardHeight);
    }

    // ---- workspace helpers ---------------------------------------------------------------
    function wsName(id) {
        const m = Services.wm.workspaces;
        for (let i = 0; i < m.count; ++i) {
            const w = m.get(i);
            if (w.wsId === id && w.name !== "" && w.name !== String(id)) return w.name;
        }
        return qsTr("Desktop %1").arg(id);
    }
    function _matches(w) { return Win.matches(w, _q); }
    function matchCount(id) { return Win.matchCount(windowsByWs[id] || [], _q); }
    function firstMatch() { return Win.firstMatch(cells, windowsByWs, _q); }
    function rebuild() {
        windowsByWs = Win.collect(Services.wm.toplevels, Services.apps);
        _syncCells();
    }
    // Tracked while closed too (debounced), so the cards for occupied
    // workspaces (strip, hidden-empty grid) already exist, wallpapers loaded,
    // when the overview opens.
    Timer { id: rebuildLater; interval: root.shown ? 0 : 250; onTriggered: root.rebuild() }
    Connections {
        target: Services.wm.toplevels
        function onCountChanged() { rebuildLater.restart(); }
        function onDataChanged() { rebuildLater.restart(); }
        function onRowsMoved() { rebuildLater.restart(); }
        function onModelReset() { rebuildLater.restart(); }
    }

    // ---- actions -------------------------------------------------------------------------
    function close() { ShellState.overviewOpen = false; }
    function switchTo(id) {
        if (id < 1) return;
        if (id !== Services.wm.activeWorkspace) Services.wm.switchWorkspace(id);
        close();
    }
    function activateWindow(winId) {
        Services.wm.activate(winId);
        close();
    }
    function closeWindow(winId) { Services.wm.close(winId); }
    function moveWindow(winId, id) {
        Services.wm.moveToWorkspace(winId, id);
        rebuild();
    }

    // Arrow keys (nav.js); wraps with ShellSettings.workspaceWrap.
    function move(dc, dr) {
        const all = cells;
        if (all.length === 0) return;
        const i = Nav.move(Nav.layoutRows(gridN, cols, all.length), Math.max(0, all.indexOf(selected)),
                           dc, dr, ShellSettings.workspaceWrap, cellRect);
        selected = all[i];
    }
    function step(d) {
        const n = cells.length;
        if (n === 0) return;
        const i = Math.max(0, cells.indexOf(selected));
        selected = cells[(i + d + n) % n];
    }

    function handleKey(event) {
        const k = event.key, mods = event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier);
        if (k === Qt.Key_Escape) {
            if (query !== "") query = "";
            else close();
        } else if (k === Qt.Key_Tab && (event.modifiers & Qt.MetaModifier)) {
            close();                                   // Super+Tab again
        } else if (k === Qt.Key_Left) move(-1, 0);
        else if (k === Qt.Key_Right) move(1, 0);
        else if (k === Qt.Key_Up) move(0, -1);
        else if (k === Qt.Key_Down) move(0, 1);
        else if (k === Qt.Key_Tab) step(1);
        else if (k === Qt.Key_Backtab) step(-1);
        else if (k === Qt.Key_Return || k === Qt.Key_Enter) {
            const w = _q !== "" ? firstMatch() : null;
            if (w) activateWindow(w.winId);
            else switchTo(selected);
        } else if (k === Qt.Key_Space && query === "") switchTo(selected);
        else if (k >= Qt.Key_1 && k <= Qt.Key_9 && query === "" && mods === 0) {
            const id = k - Qt.Key_0;
            if (id <= gridCount) switchTo(id);
        } else if (k === Qt.Key_Backspace && !field.activeFocus) {
            query = query.slice(0, -1);
        } else if (!field.activeFocus && mods === 0 && event.text.length > 0 && event.text.charCodeAt(0) >= 32) {
            query += event.text;
        } else {
            return;
        }
        event.accepted = true;
    }
    Keys.onPressed: event => root.handleKey(event)

    // ---- open / close ----------------------------------------------------------------------
    NumberAnimation {
        id: revealAnim
        target: root
        property: "reveal"
        easing.type: Easing.BezierSpline
        easing.bezierCurve: Theme.easeStandard
    }
    function _enter() {
        rebuild();
        query = "";
        dragWin = null;
        selected = Services.wm.activeWorkspace;
        revealAnim.stop();
        root.forceActiveFocus();
        // Cards' wallpapers decode asynchronously; normally they are long
        // loaded (the surface is preloaded closed), but on a first open right
        // after loading, hold the reveal at 0 until they are up (at most
        // ~160 ms) so no card appears blank and fills in afterwards.
        if (reveal > 0 || _wallsReady()) _startReveal();
        else wallGate.restart();
    }
    function _startReveal() {
        wallGate.stop();
        revealAnim.duration = Theme.dur(220);
        revealAnim.to = 1;
        revealAnim.start();
    }
    function _wallsReady() {
        for (const rep of [cards, others])
            for (let i = 0; i < rep.count; ++i) {
                const c = rep.itemAt(i);
                if (c && !c.wallReady) return false;
            }
        return true;
    }
    Timer {
        id: wallGate
        interval: 16
        repeat: true
        property int ticks: 0
        onRunningChanged: if (running) ticks = 0
        onTriggered: if (++ticks >= 10 || root._wallsReady()) root._startReveal()
    }
    function _leave() {
        wallGate.stop();
        revealAnim.stop();
        revealAnim.duration = Theme.dur(180);
        revealAnim.to = 0;
        revealAnim.start();
    }
    onOpenChanged: open ? _enter() : _leave()
    Component.onCompleted: open ? _enter() : rebuild()

    // ---- backdrop --------------------------------------------------------------------------
    OverviewBackdrop {
        anchors.fill: parent
        opacity: root.reveal
    }
    MouseArea {
        anchors.fill: parent
        enabled: root.open
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.close()
    }

    // ---- header: search --------------------------------------------------------------------
    SearchField {
        id: field
        width: Math.min(420, root.width - 2 * root.sideMargin)
        x: Math.round((root.width - width) / 2)
        y: Theme.space24 - (1 - root.reveal) * (Theme.reduceMotion ? 0 : 8)
        opacity: root.reveal
        visible: opacity > 0
        placeholderText: qsTr("Search windows")
        Accessible.name: qsTr("Search windows")
        Keys.onPressed: event => {
            const k = event.key;
            if (k === Qt.Key_Up || k === Qt.Key_Down || k === Qt.Key_Return || k === Qt.Key_Enter
                || k === Qt.Key_Tab || k === Qt.Key_Backtab || (k === Qt.Key_Escape && text === "")) {
                root.handleKey(event);
            }
        }
    }

    // ---- the grid ----------------------------------------------------------------------------
    Repeater {
        id: cards
        model: root.gridIds
        delegate: OverviewCard { ov: root }
    }

    // Workspaces past the grid.
    Text {
        x: root.stripX
        y: root.stripY + (root.stripTitleHeight - height) / 2 - Theme.space4
        width: Math.max(implicitWidth, root.width - 2 * root.stripX)
        visible: root.otherIds.length > 0 && root.reveal > 0
        opacity: root.reveal
        text: qsTr("Other workspaces")
        elide: Text.ElideRight
        font: Theme.typeBodyStrong
        color: Theme.textMuted
        Accessible.role: Accessible.Heading
    }
    Repeater {
        id: others
        model: root.otherIds
        delegate: OverviewCard { ov: root; offset: root.gridN }
    }

    // Nothing matches the search.
    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.min(root.height - root.footerHeight, root.gridY + root.gridHeight + root.stripHeight + Theme.space8)
        visible: root._q !== "" && root.firstMatch() === null && root.reveal > 0
        text: qsTr("No windows match “%1”").arg(root.query.trim())
        font: Theme.typeBody
        color: Theme.textMuted
    }

    // Keyboard hints.
    OverviewHints {
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height - root.footerHeight + Theme.space16
        opacity: root.reveal
        visible: opacity > 0 && root.width >= 720
    }

    // Window tile following the pointer while dragging.
    OverviewGhost {
        id: ghost
        z: 100
        win: root.dragWin
        overDrop: root.dropWs > 0
    }
    // Drag of a window tile: the pointer at `p` (in this item).
    function dragTo(p) {
        ghost.x = p.x - ghost.width / 2;
        ghost.y = p.y - ghost.height / 2;
        dropWs = cardAt(p.x, p.y);
    }
    function cardAt(px, py) {
        for (let i = 0; i < cells.length; ++i) {
            const r = cellRect(i);
            if (px >= r.x && px < r.x + r.width && py >= r.y && py < r.y + r.height + labelHeight)
                return cells[i];
        }
        return 0;
    }
}
