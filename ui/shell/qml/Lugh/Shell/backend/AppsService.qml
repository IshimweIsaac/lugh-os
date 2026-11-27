// Services.apps: desktop entries, dock, launching via systemd scopes.
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    // Every installed app. roles: appId, name, genericName, icon (freedesktop
    // icon name), keywords (space-separated)
    property ListModel installed: ListModel {
        ListElement { appId: "firefox"; name: "Firefox"; genericName: "Web Browser"; icon: "firefox"; keywords: "internet web browser" }
        ListElement { appId: "lugh-files"; name: "Files"; genericName: "File Manager"; icon: "system-file-manager"; keywords: "folder explorer" }
        ListElement { appId: "org.codeberg.dnkl.foot"; name: "Terminal"; genericName: "Terminal"; icon: "utilities-terminal"; keywords: "shell cmd powershell console" }
        ListElement { appId: "vlc"; name: "VLC"; genericName: "Media Player"; icon: "vlc"; keywords: "video music movie" }
        ListElement { appId: "lugh-settings"; name: "Settings"; genericName: "System Settings"; icon: "preferences-system"; keywords: "control panel preferences" }
        ListElement { appId: "lugh-store"; name: "Store"; genericName: "App Store"; icon: "system-software-install"; keywords: "install apps programs" }
        ListElement { appId: "featherpad"; name: "Text Editor"; genericName: "Text Editor"; icon: "accessories-text-editor"; keywords: "notepad txt" }
        ListElement { appId: "qalculate-qt"; name: "Calculator"; genericName: "Calculator"; icon: "accessories-calculator"; keywords: "math" }
        ListElement { appId: "qimgv"; name: "Images"; genericName: "Image Viewer"; icon: "image-viewer"; keywords: "photos pictures" }
        ListElement { appId: "qpdfview"; name: "Documents"; genericName: "PDF Viewer"; icon: "application-pdf"; keywords: "pdf reader" }
        ListElement { appId: "lugh-tasks"; name: "Tasks"; genericName: "Task Manager"; icon: "utilities-system-monitor"; keywords: "task manager processes" }
    }
    // Dock contents, in order: pinned first, then running unpinned.
    // roles: appId, name, icon, pinned (bool), running (bool),
    //        windows (int), launching (bool), attention (bool)
    property ListModel dock: ListModel {
        ListElement { appId: "firefox"; name: "Firefox"; icon: "firefox"; pinned: true; running: true; windows: 1; launching: false; attention: false }
        ListElement { appId: "lugh-files"; name: "Files"; icon: "system-file-manager"; pinned: true; running: false; windows: 0; launching: false; attention: false }
        ListElement { appId: "org.codeberg.dnkl.foot"; name: "Terminal"; icon: "utilities-terminal"; pinned: true; running: true; windows: 1; launching: false; attention: false }
        ListElement { appId: "lugh-store"; name: "Store"; icon: "system-software-install"; pinned: true; running: false; windows: 0; launching: false; attention: false }
        ListElement { appId: "lugh-settings"; name: "Settings"; icon: "preferences-system"; pinned: true; running: false; windows: 0; launching: false; attention: false }
        ListElement { appId: "vlc"; name: "VLC"; icon: "vlc"; pinned: false; running: true; windows: 1; launching: false; attention: false }
    }
    // Emitted when an app fails to start (dock shows an inline toast).
    signal launchFailed(string appId, string message)
    // Re-reads the app list if the applications dirs changed (the launcher calls it on open).
    function rescan() { root._call("apps.rescan", []); }

    function nameFor(appId) {
        for (let i = 0; i < installed.count; ++i)
            if (installed.get(i).appId === appId) return installed.get(i).name;
        return appId;
    }
    function iconFor(appId) {
        for (let i = 0; i < installed.count; ++i)
            if (installed.get(i).appId === appId) return installed.get(i).icon;
        return "application-x-executable";
    }
    // Focuses the app if running, else launches it in its own scope.
    function activate(appId) { if (root._call("apps.activate", [appId])) return;
        for (let i = 0; i < root.wm.toplevels.count; ++i) {
            const t = root.wm.toplevels.get(i);
            if (t.appId === appId) { root.wm.activate(t.winId); return; }
        }
        launch(appId);
    }
    // Always starts a new instance (middle click, "New window").
    function launch(appId) { if (root._call("apps.launch", [appId])) return;
        const idx = _dockIndex(appId);
        if (idx >= 0) dock.setProperty(idx, "launching", true);
        _launchTimer.queue.push(appId);
        _launchTimer.start();
    }
    function quit(appId) { if (root._call("apps.quit", [appId])) return;
        for (let i = root.wm.toplevels.count - 1; i >= 0; --i)
            if (root.wm.toplevels.get(i).appId === appId) root.wm.toplevels.remove(i);
        _syncRunning();
    }
    function pin(appId) { if (root._call("apps.pin", [appId])) return;
        const idx = _dockIndex(appId);
        if (idx >= 0) { dock.setProperty(idx, "pinned", true); return; }
        dock.append({ appId: appId, name: nameFor(appId), icon: iconFor(appId), pinned: true,
                      running: false, windows: 0, launching: false, attention: false });
    }
    function unpin(appId) { if (root._call("apps.unpin", [appId])) return;
        const idx = _dockIndex(appId);
        if (idx < 0) return;
        if (!dock.get(idx).running) { dock.remove(idx); return; }
        dock.setProperty(idx, "pinned", false);
        // Keep "pinned first": move it right after the last pinned item.
        let last = -1;
        for (let i = 0; i < dock.count; ++i) if (dock.get(i).pinned) last = i;
        if (last > idx) dock.move(idx, last, 1);
    }

    function _dockIndex(appId) {
        for (let i = 0; i < dock.count; ++i) if (dock.get(i).appId === appId) return i;
        return -1;
    }
    function _syncRunning() {
        for (let i = dock.count - 1; i >= 0; --i) {
            const d = dock.get(i);
            let n = 0;
            for (let j = 0; j < root.wm.toplevels.count; ++j)
                if (root.wm.toplevels.get(j).appId === d.appId) ++n;
            dock.setProperty(i, "windows", n);
            dock.setProperty(i, "running", n > 0);
            if (n === 0 && !d.pinned) dock.remove(i);
        }
    }
    property Timer _launchTimer: Timer {
        property var queue: []
        interval: 700
        onTriggered: {
            const q = queue; queue = [];
            for (const appId of q) {
                const winId = "0x" + Math.floor(Math.random() * 1e6).toString(16);
                root.wm.toplevels.append({ winId: winId, appId: appId, title: root.apps.nameFor(appId),
                                           workspace: root.wm.activeWorkspace, focused: false });
                if (root.apps._dockIndex(appId) < 0)
                    root.apps.dock.append({ appId: appId, name: root.apps.nameFor(appId), icon: root.apps.iconFor(appId),
                                            pinned: false, running: true, windows: 1, launching: false, attention: false });
                const idx = root.apps._dockIndex(appId);
                root.apps.dock.setProperty(idx, "launching", false);
                root.apps._syncRunning();
                root.wm.activate(winId);
            }
        }
    }
}
