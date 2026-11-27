// Services.launcher: search providers live in Rust: lugh-shell-core.
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    property string query: ""
    property bool searching: false
    // Flat, already ranked, grouped by `group` in display order.
    // roles: kind ("app" | "setting" | "window" | "file" | "calc" | "command"),
    //        group (display name: "Apps", "Settings", …), title, subtitle,
    //        icon (freedesktop name; symbolic Lucide name when kind != app),
    //        target (appId / winId / path / value to copy / command)
    property ListModel results: ListModel {}
    // The query the `results` model currently belongs to (lets the UI tell
    // "results for what I typed" from "still the previous query's").
    property string resultsQuery: ""
    // Shown when the query is empty. roles: appId, name, icon
    property ListModel recent: ListModel {
        ListElement { appId: "firefox"; name: "Firefox"; icon: "firefox" }
        ListElement { appId: "lugh-files"; name: "Files"; icon: "system-file-manager" }
        ListElement { appId: "org.codeberg.dnkl.foot"; name: "Terminal"; icon: "utilities-terminal" }
        ListElement { appId: "lugh-settings"; name: "Settings"; icon: "preferences-system" }
        ListElement { appId: "vlc"; name: "VLC"; icon: "vlc" }
    }
    // Synchronous in the mock; the Rust side answers in < 30 ms and streams
    // slow providers (files, Store) in later.
    function search(text) {
        query = text;
        if (root._call("launcher.search", [text])) return;   // answer: patch {query, results}
        results.clear();
        const q = text.trim().toLowerCase();
        if (!q.length) { resultsQuery = text; return; }
        if (/^[=]?[\d\s.+\-*/^()%]+$/.test(q) && /\d/.test(q) && /[+\-*/^%]/.test(q)) {
            let v = NaN;
            try { v = Function('"use strict";return (' + q.replace(/^=/, "").replace(/\^/g, "**") + ")")(); } catch (e) {}
            if (isFinite(v))
                results.append({ kind: "calc", group: qsTr("Calculator"), title: String(Math.round(v * 1e10) / 1e10),
                                 subtitle: qsTr("Press Enter to copy"), icon: "calculator", target: String(v) });
        }
        const aliases = { "control panel": "lugh-settings", "task manager": "lugh-tasks", "cmd": "org.codeberg.dnkl.foot",
                          "powershell": "org.codeberg.dnkl.foot", "add or remove programs": "lugh-store", "notepad": "featherpad" };
        const seen = {};
        for (const a in aliases)
            if (a.startsWith(q) && q.length >= 3) {
                const id = aliases[a]; seen[id] = true;
                results.append({ kind: "app", group: qsTr("Apps"), title: root.apps.nameFor(id),
                                 subtitle: qsTr("Matches ‘%1’").arg(a),
                                 icon: root.apps.iconFor(id), target: id });
            }
        for (let i = 0; i < root.apps.installed.count; ++i) {
            const a = root.apps.installed.get(i);
            if (seen[a.appId]) continue;
            const hay = (a.name + " " + a.genericName + " " + a.keywords).toLowerCase();
            if (hay.indexOf(q) >= 0)
                results.append({ kind: "app", group: qsTr("Apps"), title: a.name, subtitle: a.genericName, icon: a.icon, target: a.appId });
        }
        for (let i = 0; i < root.wm.toplevels.count; ++i) {
            const t = root.wm.toplevels.get(i);
            if (t.title.toLowerCase().indexOf(q) >= 0)
                results.append({ kind: "window", group: qsTr("Open windows"), title: t.title,
                                 subtitle: qsTr("Switch to window"), icon: root.apps.iconFor(t.appId), target: t.winId });
        }
        const settings = [["Wi-Fi", "network/wifi", "wifi"], ["Bluetooth", "bluetooth", "bluetooth"], ["Wallpaper", "appearance/wallpaper", "image"],
                          ["Dark mode", "appearance/theme", "moon"], ["Display", "display", "monitor"], ["Sound", "sound", "volume-2"]];
        for (const s of settings)
            if (s[0].toLowerCase().indexOf(q) >= 0)
                results.append({ kind: "setting", group: qsTr("Settings"), title: s[0], subtitle: qsTr("Settings"), icon: s[2], target: s[1] });
        const files = [["Rwanda trip budget.ods", "~/Documents"], ["Lugh pitch.pdf", "~/Documents"], ["IMG_2041.jpg", "~/Pictures"]];
        for (const f of files)
            if (f[0].toLowerCase().indexOf(q) >= 0)
                results.append({ kind: "file", group: qsTr("Files"), title: f[0], subtitle: f[1], icon: "file", target: f[1] + "/" + f[0] });
        if (q.startsWith(">"))
            results.append({ kind: "command", group: qsTr("Run"), title: text.trim().slice(1).trim(),
                             subtitle: qsTr("Run in Terminal"), icon: "terminal", target: text.trim().slice(1).trim() });
        resultsQuery = text;
    }
    // Ctrl+Enter: open the file's location / the app's details.
    function activateSecondary(index) { if (root._call("launcher.activateSecondary", [index])) return;
        const r = results.get(index);
        if (r) console.info("[mock] launcher secondary", r.kind, r.target);
    }
    function activate(index) { if (root._call("launcher.activate", [index])) return;
        const r = results.get(index);
        if (!r) return;
        if (r.kind === "app") root.apps.activate(r.target);
        else if (r.kind === "window") root.wm.activate(r.target);
        else console.info("[mock] launcher activate", r.kind, r.target);
    }
}
