// The mock app windows of the desktop preview (preview.qml): Files, a
// terminal and a browser, stacked and focused like the real thing and kept
// in step with Services.wm.focusedAppId.
pragma ComponentBehavior: Bound
import QtQuick
import Lugh.UI
import Lugh.Shell

Item {
    id: windows
    visible: Services.wm.activeWorkspace === 1

    // Bottom → top. raise() moves an id to the end.
    property var stack: ["files", "terminal", "browser"]
    readonly property string focusedId: stack[stack.length - 1]
    function raise(id) {
        const s = stack.filter(x => x !== id);
        s.push(id);
        stack = s;
    }
    function focusWindow(id) {
        raise(id);
        if (Services.live) return;
        const map = { browser: "0x1", terminal: "0x2" };
        if (map[id]) {
            Services.wm.activate(map[id]);
        } else {
            Services.wm.focusedAppId = "lugh-files";
            Services.wm.focusedAppName = "Files";
            Services.wm.focusedTitle = "Documents";
        }
    }
    Connections {
        target: Services.wm
        function onFocusedAppIdChanged() {
            const map = { "firefox": "browser", "org.codeberg.dnkl.foot": "terminal", "lugh-files": "files" };
            const id = map[Services.wm.focusedAppId];
            if (id && id !== windows.focusedId) windows.raise(id);
        }
    }

    // Floating windows, 12 px or more clear of the islands' zone.
    MockWindow {
        title: "Documents"
        x: Math.round(windows.width * 0.05)
        y: Math.round(windows.height * 0.07)
        width: Math.round(windows.width * 0.42)
        height: Math.round(windows.height * 0.56)
        z: windows.stack.indexOf("files")
        focused: windows.focusedId === "files"
        onActivated: windows.focusWindow("files")
        FilesContent { anchors.fill: parent }
    }
    MockWindow {
        title: "amara@lugh-laptop: ~"
        bodyColor: "#1C1B19"
        titleBarColor: Theme.dark ? "#1C1B19" : "#262522"
        titleColor: focused ? "#EDEBE6" : "#A29D94"
        x: Math.round(windows.width * 0.57)
        y: Math.round(windows.height * 0.44)
        width: Math.round(windows.width * 0.38)
        height: Math.round(windows.height * 0.48)
        z: windows.stack.indexOf("terminal")
        focused: windows.focusedId === "terminal"
        onActivated: windows.focusWindow("terminal")
        TerminalContent { anchors.fill: parent }
    }
    MockWindow {
        title: "Lugh — Mozilla Firefox"
        bodyColor: Theme.surface
        titleBarColor: Theme.bg
        x: Math.round(windows.width * 0.2)
        y: Math.round(windows.height * 0.03)
        width: Math.round(windows.width * 0.55)
        height: Math.round(windows.height * 0.86)
        z: windows.stack.indexOf("browser")
        focused: windows.focusedId === "browser"
        onActivated: windows.focusWindow("browser")
        BrowserContent { anchors.fill: parent }
    }
}
