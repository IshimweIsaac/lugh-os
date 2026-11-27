// The panel's keyboard navigation (Super+B, or Tab in the preview):
// Left/Right/Home/End and Tab/Shift+Tab move across every item (the panel is
// its own focus chain), Enter/Space activate a tile, Menu / Shift+F10 open
// the context menu, Esc gives the keyboard back.
import QtQuick

QtObject {
    id: keys

    required property Item panel     // the Panel
    required property Item leftGroup // PanelLeft
    required property Item appsItem      // PanelApps
    required property Item trayItem

    // Every focusable item, left to right.
    function items() {
        const out = [];
        for (const b of [leftGroup.startBtn, leftGroup.searchBtn, leftGroup.wsGrid]) if (b.visible) out.push(b);
        const list = appsItem.list;
        for (let i = 0; i < list.count; ++i) { const t = list.itemAtIndex(i); if (t) out.push(t); }
        out.push(appsItem.trash, trayItem);
        return out;
    }
    function focus(i) {
        const all = items();
        i = Math.max(0, Math.min(all.length - 1, i));
        const t = all[i];
        if (!t) return;
        if (panel._overflow && t.index !== undefined && t !== appsItem.trash) appsItem.list.positionViewAtIndex(t.index, ListView.Contain);
        t.forceActiveFocus(Qt.TabFocusReason);
    }
    function handle(event, item) {
        const k = event.key;
        const all = items();
        const i = all.indexOf(item);
        const isTile = item === appsItem.trash || (item.appId !== undefined && item.index !== undefined);
        if (k === Qt.Key_Left) focus(i - 1);
        else if (k === Qt.Key_Right) focus(i + 1);
        else if (k === Qt.Key_Home) focus(0);
        else if (k === Qt.Key_End) focus(all.length - 1);
        else if (k === Qt.Key_Tab && !(event.modifiers & Qt.ShiftModifier)) focus((i + 1) % all.length);
        else if (k === Qt.Key_Backtab || k === Qt.Key_Tab) focus((i - 1 + all.length) % all.length);
        else if (k === Qt.Key_Escape) panel.releaseKeyboard();
        else if (isTile && (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space)) {
            // The app (or the file manager) takes the keyboard.
            panel.releaseKeyboard();
            item.activated();
        } else if (k === Qt.Key_Menu || (k === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))) {
            if (item === appsItem.trash) panel._openMenu(appsItem.list.count);
            else if (isTile) panel._openMenu(item.index);
            else item.contextRequested();
        } else return;
        event.accepted = true;
    }
}
