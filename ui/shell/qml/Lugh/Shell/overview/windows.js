// The overview's window index and search matching.
.pragma library

// { wsId: [window, …] } from Services.wm.toplevels (rows with geometry and
// app name / icon from `apps`); focused window last, so it is drawn on top.
function collect(toplevels, apps) {
    const by = {};
    for (let i = 0; i < toplevels.count; ++i) {
        const t = toplevels.get(i);
        if (t.workspace < 1) continue;   // special workspaces (minimized)
        const w = {
            winId: t.winId, appId: t.appId, title: t.title, focused: t.focused,
            appName: apps.nameFor(t.appId), icon: apps.iconFor(t.appId),
            x: t.x || 0, y: t.y || 0, width: t.width || 0, height: t.height || 0,
            monitorWidth: t.monitorWidth || 0, monitorHeight: t.monitorHeight || 0,
            order: i,
        };
        (by[t.workspace] = by[t.workspace] || []).push(w);
    }
    for (const k in by) by[k].sort((a, b) => (a.focused - b.focused) || (a.order - b.order));
    return by;
}

// Window `w` matches the lower-cased query `q` by title, app name or app id.
function matches(w, q) {
    return q === "" || w.title.toLowerCase().indexOf(q) >= 0 || w.appName.toLowerCase().indexOf(q) >= 0
        || w.appId.toLowerCase().indexOf(q) >= 0;
}

function matchCount(list, q) {
    let n = 0;
    for (const w of list) if (matches(w, q)) ++n;
    return n;
}

// The first match in card order (topmost window of each card first), or null.
function firstMatch(ids, by, q) {
    for (const id of ids)
        for (const w of (by[id] || []).slice().reverse())
            if (matches(w, q)) return w;
    return null;
}
