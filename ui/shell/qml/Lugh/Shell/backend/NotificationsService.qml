// Services.notifications: org.freedesktop.Notifications server.
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    property bool dnd: false
    function setDnd(on) { dnd = on; root._call("notifications.setDnd", [on]); }
    // On-screen toasts, newest first, max 3 shown by the UI.
    // roles: nid (int), appName, appIcon, summary, body, urgency (0 low,
    //        1 normal, 2 critical), time (epoch ms), actions (JSON string of
    //        [{key, label}]), image (URL or "")
    property ListModel popups: ListModel {}
    // History, newest first. Same roles as popups.
    property ListModel history: ListModel {
        ListElement { nid: 3; appName: "Firefox"; appIcon: "firefox"; summary: "Download complete"; body: "lugh-0.1-amd64.iso (1.9 GB) finished downloading."; urgency: 1; time: 0; actions: "[{\"key\":\"open\",\"label\":\"Open folder\"}]"; image: "" }
        ListElement { nid: 2; appName: "Calendar"; appIcon: "x-office-calendar"; summary: "Design review in 15 minutes"; body: "Shell visuals with Keza and Jean-Paul"; urgency: 1; time: 0; actions: "[]"; image: "" }
        ListElement { nid: 1; appName: "System"; appIcon: "preferences-system"; summary: "Updates ready"; body: "12 updates are ready to install. A snapshot is taken first."; urgency: 0; time: 0; actions: "[{\"key\":\"install\",\"label\":\"Install now\"}]"; image: "" }
    }
    readonly property int count: history.count
    property int _next: 10
    signal actionInvoked(int nid, string key)

    // actions: array of {key, label} or a JSON string (key "default" = click on
    // the body, not shown as a button); image: URL; appIcon: icon override.
    function notify(appName, summary, body, urgency, actions, image, appIcon) {
        if (root._call("notifications.notify", [appName, summary, body || "", urgency === undefined ? 1 : urgency,
                                                 actions || [], image || "", appIcon || ""])) return -1;
        const acts = actions === undefined ? "[]" : (typeof actions === "string" ? actions : JSON.stringify(actions));
        const n = { nid: _next++, appName: appName, appIcon: appIcon || root.apps.iconFor(appName.toLowerCase()), summary: summary,
                    body: body || "", urgency: urgency === undefined ? 1 : urgency, time: Date.now(), actions: acts, image: image || "" };
        history.insert(0, n);
        if (!dnd || n.urgency === 2) popups.insert(0, n);
        return n.nid;
    }
    // Removes the toast only (it stays in history).
    function expire(nid) { if (root._call("notifications.expire", [nid])) return; _removeFrom(popups, nid); }
    // Removes from toasts and history.
    function dismiss(nid) { if (root._call("notifications.dismiss", [nid])) return; _removeFrom(popups, nid); _removeFrom(history, nid); }
    function clearAll() { if (root._call("notifications.clearAll", [])) return; popups.clear(); history.clear(); }
    function invokeAction(nid, key) { if (root._call("notifications.invokeAction", [nid, key])) return; actionInvoked(nid, key); dismiss(nid); }
    function _removeFrom(model, nid) {
        for (let i = 0; i < model.count; ++i) if (model.get(i).nid === nid) { model.remove(i); return; }
    }
    Component.onCompleted: {
        const now = Date.now();
        const ages = [4, 38, 125];
        for (let i = 0; i < history.count; ++i) history.setProperty(i, "time", now - ages[i] * 60000);
    }
}
