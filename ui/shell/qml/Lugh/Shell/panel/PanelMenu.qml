// The panel's context menu: an app's menu (its windows, New Window,
// Pin/Unpin, Quit), the Trash's, or the panel's own (right click on empty
// space); entries come from menus.js. Focus returns to the tile on close
// when the menu was opened from the keyboard.
import QtQuick
import Lugh.UI
import Lugh.Shell
import "../dock"
import "menus.js" as Menus

DockMenu {
    id: menu

    required property Item panel     // the Panel
    // Tile tileIndex the menu is for (the app count = the Trash); −1 = the panel menu.
    property int tileIndex: -1
    property string appId: ""
    property bool _restoreFocus: false

    function openFor(i) {
        const p = menu.panel, tile = p._tileAt(i);
        if (!tile) return;
        let entries;
        if (i === p._n) {
            appId = "";
            entries = Menus.trashEntries(Services, p._openTrash, tile.full);
        } else {
            const d = p._model.get(i);
            appId = d.appId;
            entries = Menus.appEntries(Services, d);
        }
        tileIndex = i;
        _restoreFocus = tile.activeFocus;
        const o = tile.iconBox.mapToItem(p, 0, 0);
        popup(entries, Qt.rect(o.x, o.y, p._size, p._size), tile.iconBox.radius,
              o.x - tile.shift + p._size / 2, p._pillRestY - Theme.space8);
    }
    // At pill x `px`.
    function openPanel(px) {
        const p = menu.panel, cx = p._pillX + px;
        tileIndex = -1;
        appId = "";
        _restoreFocus = false;
        popup(Menus.panelEntries(ShellSettings, ShellState), Qt.rect(cx - 4, p._pillRestY + p.barHeight / 2 - 4, 8, 8), 4,
              cx, p._pillRestY - Theme.space8);
    }
    // The model changed under an open app menu: follow the app to its new
    // tileIndex `at` (−1: it left the panel, close); `count` = the Trash's tileIndex.
    function follow(at, count) {
        if (!opened || tileIndex < 0) return;
        if (appId === "") tileIndex = count;
        else if (at < 0) close();
        else tileIndex = at;
    }

    onClosed: {
        const t = tileIndex >= 0 ? panel._tileAt(tileIndex) : null;
        if (t && _restoreFocus) t.forceActiveFocus(Qt.TabFocusReason);
        tileIndex = -1;
        appId = "";
    }
}
