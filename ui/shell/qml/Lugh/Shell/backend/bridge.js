// Applies backend events (docs/specs/shell-bridge.md) to the Services
// singleton: snapshots, patches and one-shot signals.
.pragma library

const serviceNames = ["session", "wm", "apps", "launcher", "notifications", "trash", "network",
    "bluetooth", "audio", "display", "power", "media", "keyboard", "appearance", "osd", "shell"];

// Empties every ListModel of every service (before a live snapshot).
function clearModels(services) {
    for (const n of serviceNames) {
        const svc = services[n];
        for (const k in svc) {
            const v = svc[k];
            if (v && typeof v === "object" && typeof v.clear === "function" && typeof v.count === "number") v.clear();
        }
    }
}

function onEvent(services, theme, json) {
    let e;
    try { e = JSON.parse(json); } catch (err) { console.warn("Services: bad event", err); return; }
    if (e.t === "snapshot") {
        for (const n in e.d) if (services[n]) applyPatch(services, theme, n, e.d[n]);
    } else if (e.t === "patch") {
        if (services[e.s]) applyPatch(services, theme, e.s, e.d);
    } else if (e.t === "signal") {
        const svc = services[e.s];
        if (svc && typeof svc[e.n] === "function") svc[e.n].apply(svc, e.a || []);
        else console.warn("Services: unknown signal", e.s, e.n);
    }
}

// appearance keys the mock reads from Theme: written to Theme instead.
const themeKeys = { dark: "dark", accent: "accentName", reduceMotion: "reduceMotion", transparency: "transparency" };

function applyPatch(services, theme, name, d) {
    const svc = services[name];
    // Launcher answers carry the query they belong to; drop stale ones.
    if (name === "launcher" && d.query !== undefined && d.query !== svc.query) return;
    if (name === "launcher" && d.results !== undefined && d.query !== undefined) svc.resultsQuery = d.query;
    for (const k in d) {
        const v = d[k], cur = svc[k];
        if (name === "appearance" && themeKeys[k]) { theme[themeKeys[k]] = v; continue; }
        if (name === "appearance" && k === "wallpaperDir" && v === "") continue;   // keep the preview's dir
        if (cur === undefined) { console.warn("Services: unknown property", name + "." + k); continue; }
        if (Array.isArray(v) && cur && typeof cur === "object" && typeof cur.setProperty === "function")
            sync(cur, v, services._keys[name + "." + k]);
        else
            svc[k] = v;
    }
}

// Updates `model` in place to match `arr`, matching rows by `key` (or by
// position without one) so delegates survive updates.
function sync(model, arr, key) {
    for (let i = 0; i < arr.length; ++i) {
        const item = arr[i];
        let j = key ? -1 : (i < model.count ? i : -1);
        if (key) for (let k = i; k < model.count; ++k) if (model.get(k)[key] === item[key]) { j = k; break; }
        if (j < 0) { model.insert(i, item); continue; }
        if (j !== i) model.move(j, i, 1);
        model.set(i, item);
    }
    if (model.count > arr.length) model.remove(arr.length, model.count - arr.length);
}
