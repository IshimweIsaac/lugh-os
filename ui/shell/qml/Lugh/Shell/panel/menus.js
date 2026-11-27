// Entries for the panel's context menus (DockMenu.popup). Built on every
// open: the window list and Quit depend on the app's state. Actions capture
// the appId / winId, so they stay right when the model changes while the menu
// is open. `services` is the Services singleton.
.pragma library

function trashEntries(services, openTrash, trashFull) {
    return [
        { text: qsTr("Open Trash"), iconName: "folder-open", action: openTrash },
        { text: qsTr("Empty Trash…"), iconName: "trash-2", danger: true,
          enabled: trashFull || services.trash === undefined,
          confirm: { title: qsTr("Empty the Trash?"),
                     body: qsTr("Everything in it is deleted for good. This can’t be undone."),
                     actionText: qsTr("Empty Trash"),
                     action: function () {
                         if (services.trash !== undefined) services.trash.empty();
                         else console.info("[panel] Services.trash missing; empty Trash");
                     } } },
    ];
}

// `d`: the app's row in Services.apps.dock.
function appEntries(services, d) {
    const appId = d.appId, name = d.name;
    const entries = [];
    const tl = services.wm.toplevels;
    for (let j = 0; j < tl.count; ++j) {
        const t = tl.get(j);
        if (t.appId !== appId) continue;
        const winId = t.winId;
        entries.push({ text: t.title || name, iconName: t.focused ? "check" : "app-window",
                       action: () => services.wm.activate(winId) });
    }
    if (entries.length > 0) entries.push({ separator: true });
    entries.push({ text: qsTr("New Window"), iconName: "plus", action: () => services.apps.launch(appId) });
    if (d.pinned) entries.push({ text: qsTr("Unpin from Panel"), iconName: "pin-off", action: () => services.apps.unpin(appId) });
    else entries.push({ text: qsTr("Pin to Panel"), iconName: "pin", action: () => services.apps.pin(appId) });
    if (d.running) {
        entries.push({ separator: true });
        entries.push({ text: qsTr("Quit"), iconName: "x", action: () => services.apps.quit(appId) });
    }
    return entries;
}

// The panel's own menu (right click on empty space). `settings` is
// ShellSettings, `state` ShellState.
function panelEntries(settings, state) {
    const left = settings.panelAlignment === "left";
    return [
        { text: qsTr("Customize Panel…"), iconName: "settings", action: () => state.openCustomize("panel") },
        { separator: true },
        { text: qsTr("Auto-hide"), iconName: settings.panelAutohide ? "check" : "",
          action: () => settings.panelAutohide = !settings.panelAutohide },
        { text: qsTr("Floating"), iconName: settings.panelFloating ? "check" : "",
          action: () => settings.panelFloating = !settings.panelFloating },
        { text: qsTr("Magnify Icons"), iconName: settings.panelMagnify ? "check" : "",
          action: () => settings.panelMagnify = !settings.panelMagnify },
        { separator: true },
        { text: left ? qsTr("Center Apps") : qsTr("Align Apps Left"),
          iconName: left ? "align-center" : "align-left",
          action: () => settings.panelAlignment = left ? "center" : "left" },
    ];
}
