// Services.wm: workspaces and windows (Hyprland adapter).
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    // roles: wsId (int), name (string), occupied (bool)
    property ListModel workspaces: ListModel {
        ListElement { wsId: 1; name: "1"; occupied: true }
        ListElement { wsId: 2; name: "2"; occupied: true }
        ListElement { wsId: 3; name: "3"; occupied: false }
        ListElement { wsId: 4; name: "4"; occupied: false }
    }
    property int activeWorkspace: 1
    property string focusedAppId: "firefox"
    property string focusedAppName: "Firefox"
    property string focusedTitle: "Lugh — Mozilla Firefox"
    // True when a window on the active workspace overlaps the dock area
    // (drives dock auto-hide).
    property bool dockOverlapped: false
    property bool available: true   // false ⇒ no compositor connection (dev host, reconnecting)
    // Name of the focused output (Qt screen name, e.g. "eDP-1"); "" when unknown.
    property string activeOutput: ""
    // roles: winId (string), appId, title, workspace (int), focused (bool),
    // x, y, width, height (int, logical px relative to the window's monitor
    // origin; 0 when unknown), monitorWidth, monitorHeight (int, logical px),
    // monitor (string, output name of the window's monitor, e.g. "eDP-1"; "" when unknown)
    property ListModel toplevels: ListModel {
        ListElement { winId: "0x1"; appId: "firefox"; title: "Lugh — Mozilla Firefox"; workspace: 1; focused: true
                      x: 120; y: 60; width: 1100; height: 760; monitorWidth: 1920; monitorHeight: 1080; monitor: "eDP-1" }
        ListElement { winId: "0x2"; appId: "org.codeberg.dnkl.foot"; title: "amara@lugh-laptop: ~"; workspace: 1; focused: false
                      x: 1060; y: 380; width: 720; height: 460; monitorWidth: 1920; monitorHeight: 1080; monitor: "eDP-1" }
        ListElement { winId: "0x3"; appId: "vlc"; title: "VLC media player"; workspace: 2; focused: false
                      x: 360; y: 160; width: 1200; height: 700; monitorWidth: 1920; monitorHeight: 1080; monitor: "eDP-1" }
    }
    function switchWorkspace(wsId) { root._call("wm.switchWorkspace", [wsId]); activeWorkspace = wsId; }
    // Move a window to another workspace without following it.
    function moveToWorkspace(winId, wsId) { if (root._call("wm.moveToWorkspace", [winId, wsId])) return;
        for (let i = 0; i < toplevels.count; ++i)
            if (toplevels.get(i).winId === winId) toplevels.setProperty(i, "workspace", wsId);
    }
    function activate(winId) { if (root._call("wm.activate", [winId])) return;
        for (let i = 0; i < toplevels.count; ++i) {
            const t = toplevels.get(i);
            toplevels.setProperty(i, "focused", t.winId === winId);
            if (t.winId === winId) {
                focusedAppId = t.appId;
                focusedTitle = t.title;
                focusedAppName = root.apps.nameFor(t.appId);
                activeWorkspace = t.workspace;
            }
        }
    }
    function close(winId) { if (root._call("wm.close", [winId])) return;
        for (let i = 0; i < toplevels.count; ++i)
            if (toplevels.get(i).winId === winId) { toplevels.remove(i); break; }
        root.apps._syncRunning();
    }
}
