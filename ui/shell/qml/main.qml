// lugh-shell — production root (Lugh mode, "liquid" islands). Composes the
// shell surfaces into wlr-layer-shell windows (LayerShellQt) on Hyprland.
// Loaded by the Rust host (ui/shell/src, context objects LughBackend and
// LughNative); also runs with plain qml6 on the mock Services
// (scripts/shell-run.sh, nested headless KWin).
//
//   every screen:  LockScreen (overlay, exclusive keyboard, only while locked)
//                  Wallpaper  (background)
//                  Panel      (top layer; bottom edge, namespace "lugh-dock";
//                              exclusive zone from the panel; input =
//                              Panel.inputRects). There is no top bar.
//   active screen (the compositor picks the focused output on every map):
//                  LughMenu, Launcher, ControlCenter, NotificationCenter,
//                  Overview, Customize (overlay, full screen, mapped only
//                  while `shown`),
//                  NotificationPopups (overlay, top-right, content-sized)
//
// Appearance: ShellSettings (the user's lugh-shell.conf) drives Theme.dark,
// accentName, transparency, reduceMotion and animationScale, at start and on
// every change. Low power still forces glass off and reduced motion on (the
// user's values return when it clears). The dev flags below (--dark,
// --accent, --reduce-motion) are written into ShellSettings only with
// --dev-config, which scripts/shell-run.sh passes together with a throwaway
// XDG_CONFIG_HOME, so Customize shows them and the user's real config is
// never written; without --dev-config they override Theme for the run only.
//
// Keyboard: Super+B (FocusPanel) → ShellState.focusPanelRequested → the panel
// on the active output enters keyboard mode; its window is then
// keyboard-exclusive and activated until the panel gives the keyboard back
// (Esc, activation, an overlay opening).
//
// Active output: Services.wm.activeOutput (a Qt screen name; "" or unknown →
// the primary, i.e. first, screen). Only that screen's panel publishes
// ShellState geometry, in output-local coordinates (overlay windows cover
// their own output).
//
// Screens: window sizes bind to the output's QQuickScreenInfo (width/height
// notify on resolution, scale and rotation changes), outputs are added and
// removed by name on hot-plug.
//
// Start-up order (docs/dev/shell-performance.md):
//   1. locked at start (restart while locked): the lock windows first, the
//      desktop behind them only after the lock's first frame;
//   2. Wallpaper, Panel synchronously → first frame → Services.shell.ready();
//   3. the rest one at a time, asynchronously, while idle (or at once when an
//      overlay is asked for before its turn). `--lazy-overlays` skips step 3:
//      an overlay is then created on its first open. An overlay asked for
//      before it has loaded is created closed, synchronously, and opened on
//      the next turn of the event loop, so its open animation always starts
//      from a complete surface (never from one created already open).
//
// API notes (details in ui/shell/README.md):
//   - Only the LayerShellQt QML API of Debian trixie (layer-shell-qt 6.3.4) is
//     used: layer, anchors, exclusionZone, keyboardInteractivity, scope,
//     screenConfiguration. `margins` can't be set from QML on Qt 6.8, so the
//     toasts carry their offsets as transparent padding inside the window.
//   - "On the active screen" uses `wantsToBeOnActiveScreen` when the installed
//     LayerShellQt has it (6.6+) and `screenConfiguration: ScreenFromCompositor`
//     otherwise (trixie).
//   - Input regions go through LughNative.setInputRegion(window, [rect…])
//     (window coordinates), at most once per frame. Without LughNative (qml6)
//     the transparent parts of the panel and toast windows take clicks.
//   - Every surface is created through Qt.createComponent("Lugh.Shell", type):
//     a surface that is missing or fails to compile logs one warning and the
//     rest of the shell still runs. The window templates live in
//     Lugh/Shell/frame/ (LayerWindow, OverlayWindow, ScreenWindows).
//
// Dev flags (after `--`): --dark, --accent <name>, --reduce-motion,
// --dev-config (write those into ShellSettings; only with a throwaway
// config), --wallpaper-dir <file URL/> (default in the source tree: the
// repo's branding/wallpapers/), --lazy-overlays, --no-media (mock: nothing
// playing), --idle-report <s> (count frames per window for s seconds
// once settled, print them; scripts/shell-run.sh --nested reads it).
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import Lugh.UI
import Lugh.Shell
import "Lugh/Shell/frame"

QtObject {
    id: shell

    // ---- dev flags ----------------------------------------------------------
    readonly property var _args: Qt.application.arguments
    function _arg(name, fallback) {
        const i = _args.indexOf(name);
        return i >= 0 && i + 1 < _args.length ? _args[i + 1] : fallback;
    }
    readonly property bool lazyOverlays: _args.indexOf("--lazy-overlays") >= 0
    readonly property int idleReportSecs: Number(_arg("--idle-report", 0))

    Component.onCompleted: {
        // Before anything can load an image (Wallpaper, Customize thumbnails).
        const wpDir = _arg("--wallpaper-dir", "") || _sourceTreeWallpapers();
        if (wpDir !== "") Services.appearance.wallpaperDir = wpDir;
        // The host attaches before loading this file; qml6 has no backend.
        if (typeof LughBackend !== "undefined" && LughBackend && !Services.live) Services.attach(LughBackend);
        if (_appearance.devConfig) {
            if (_args.indexOf("--dark") >= 0) ShellSettings.dark = true;
            if (_arg("--accent", "") !== "") ShellSettings.accent = _arg("--accent", "");
            if (_args.indexOf("--reduce-motion") >= 0) ShellSettings.reduceMotion = true;
        }
        _appearance.applySettings();
        // Mock only: the media equalizer in the tray animates while playing.
        if (_args.indexOf("--no-media") >= 0 && !Services.live) Services.media.playing = false;
        startLocked = Services.session.locked;
        _appearance.applyLowPower();
        _syncScreens();     // creates the per-screen windows
    }

    // Run from the source tree (ui/shell/qml/main.qml, not installed under
    // /usr and not embedded): the repo's wallpapers, so nothing probes
    // /usr/share/backgrounds/lugh when lugh-branding isn't installed.
    function _sourceTreeWallpapers() {
        const self = Qt.resolvedUrl("main.qml").toString();
        if (!self.startsWith("file://") || self.startsWith("file:///usr/") || !/\/ui\/shell\/qml\/main\.qml$/.test(self))
            return "";
        return Qt.resolvedUrl("../../../branding/wallpapers/").toString();
    }

    // ShellSettings → Theme, low power (frame/AppearanceSync.qml).
    readonly property AppearanceSync _appearance: AppearanceSync { args: shell._args }

    // ---- helpers --------------------------------------------------------------
    readonly property var _components: ({})
    // Component for a Lugh.Shell surface type, or null (warned once).
    function surface(type) {
        if (!type) return null;
        if (_components[type] !== undefined) return _components[type];
        const c = Qt.createComponent("Lugh.Shell", type);
        if (c.status === Component.Error) {
            console.warn("lugh-shell: surface", type, "unavailable:", c.errorString().trim());
            _components[type] = null;
        } else {
            _components[type] = c;
        }
        return _components[type];
    }
    readonly property bool hasNative: typeof LughNative !== "undefined" && LughNative !== null
    // Ask the compositor to map `attached`'s window on the focused output.
    function placeOnActiveScreen(attached) {
        if ("wantsToBeOnActiveScreen" in attached) attached.wantsToBeOnActiveScreen = true;
        else attached.screenConfiguration = LayerShell.Window.ScreenFromCompositor;
    }
    // Rects (surface coordinates) moved by (dx, dy) into window coordinates.
    function offsetRects(rects, dx, dy) {
        const out = [];
        for (let i = 0; rects && i < rects.length; ++i) {
            const r = rects[i];
            if (r && r.width > 0 && r.height > 0) out.push(Qt.rect(r.x + dx, r.y + dy, r.width, r.height));
        }
        return out;
    }

    // ---- start-up sequencing ----------------------------------------------------
    // Locked when the shell started: the desktop waits for the lock's frame.
    property bool startLocked: false
    property bool lockFrame: false
    readonly property bool desktopGate: !startLocked || lockFrame
    // True once a panel has its first frame on screen.
    property bool firstFrame: false
    function _barFrame() {
        if (firstFrame) return;
        firstFrame = true;
        Services.shell.ready();
        console.info("lugh-shell: first-frame-epoch-ms", Date.now());
        if (idleReportSecs > 0) _idleSettle.start();
    }
    // No frame within 2 s (no output, broken surface): go on anyway.
    readonly property Timer _frameFallback: Timer {
        interval: 2000
        running: !shell.firstFrame || (shell.startLocked && !shell.lockFrame)
        onTriggered: { shell.lockFrame = true; shell._barFrame(); }
    }
    // Deferred windows load one after the other: `stage` is the `order` of
    // the one whose turn it is.
    property int stage: 0
    readonly property Timer _stageStep: Timer {
        interval: 30
        onTriggered: shell.stage += 1
    }

    // ---- idle report (dev) --------------------------------------------------------
    property bool counting: false
    readonly property var _windows: []
    readonly property Timer _idleSettle: Timer {
        interval: 3000
        onTriggered: {
            for (const w of shell._windows) w.frames = 0;
            shell.counting = true;
            console.info("lugh-shell: idle-start");
            shell._idleEnd.start();
        }
    }
    readonly property Timer _idleEnd: Timer {
        interval: shell.idleReportSecs * 1000
        onTriggered: {
            shell.counting = false;
            let total = 0;
            const parts = [];
            for (const w of shell._windows) {
                total += w.frames;
                parts.push(w.namespace + (w.screen ? "@" + w.screen.name : "") + "=" + w.frames
                           + (w.visible ? "" : "(unmapped)"));
            }
            console.info("lugh-shell: idle-frames total=" + total + " in " + shell.idleReportSecs + "s: " + parts.join(" "));
        }
    }

    // ---- screens (hot-plug: delegates are added/removed per output name) -----------
    readonly property ListModel _screens: ListModel {}
    function screenNamed(name) {
        const list = Qt.application.screens;
        for (let i = 0; i < list.length; ++i) if (list[i].name === name) return list[i];
        return null;
    }
    function _syncScreens() {
        const names = Qt.application.screens.map(s => s.name);
        for (let i = _screens.count - 1; i >= 0; --i)
            if (names.indexOf(_screens.get(i).name) < 0) _screens.remove(i);
        names.forEach(n => {
            let found = false;
            for (let i = 0; i < _screens.count; ++i) if (_screens.get(i).name === n) found = true;
            if (!found) _screens.append({ name: n, primary: false });
        });
        for (let i = 0; i < _screens.count; ++i)
            _screens.setProperty(i, "primary", _screens.get(i).name === names[0]);
    }
    readonly property Connections _screenWatch: Connections {
        target: Qt.application
        function onScreensChanged() { shell._syncScreens(); }
    }

    // ---- per-screen surfaces (frame/ScreenWindows.qml) ------------------------------
    readonly property Instantiator perScreen: Instantiator {
        model: shell._screens
        delegate: ScreenWindows { shell: shell }
    }

    // ---- active-screen surfaces --------------------------------------------------------
    // Toasts: top-right corner, content-sized (no top bar any more). The
    // offsets from the edges (10 px) are transparent padding.
    // Mapped as soon as there is a popup, even at 1×1: layouts only compute
    // implicit sizes once polished in a visible window.
    readonly property Window notificationPopups: LayerWindow {
        shell: shell
        surfaceType: "NotificationPopups"
        namespace: "lugh-notifications"
        onActiveScreen: true
        deferred: true
        order: 0
        wanted: Services.notifications.popups.count > 0
        padTop: 10
        padRight: 10
        width: Math.max(1, surfaceImplicitWidth + padRight)
        height: Math.max(1, surfaceImplicitHeight + padTop)
        visible: surface !== null && (surface.shown === true || Services.notifications.popups.count > 0)
        LayerShell.Window.layer: LayerShell.Window.LayerOverlay
        LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorRight
        LayerShell.Window.exclusionZone: 0
        inputRects: !surface ? null
            : surface.inputRects ? shell.offsetRects(surface.inputRects, 0, padTop)
            : [Qt.rect(0, padTop, surfaceImplicitWidth, surfaceImplicitHeight)]
    }
    readonly property Window launcher: OverlayWindow {
        shell: shell
        surfaceType: "Launcher"; namespace: "lugh-launcher"
        order: 1; stateKey: "launcherOpen"; wanted: ShellState.launcherOpen
    }
    readonly property Window controlCenter: OverlayWindow {
        shell: shell
        surfaceType: "ControlCenter"; namespace: "lugh-controlcenter"
        order: 2; stateKey: "controlCenterOpen"; wanted: ShellState.controlCenterOpen
    }
    readonly property Window notificationCenter: OverlayWindow {
        shell: shell
        surfaceType: "NotificationCenter"; namespace: "lugh-notification-center"
        order: 3; stateKey: "notificationCenterOpen"; wanted: ShellState.notificationCenterOpen
    }
    readonly property Window lughMenu: OverlayWindow {
        shell: shell
        surfaceType: "LughMenu"; namespace: "lugh-menu"
        order: 4; stateKey: "lughMenuOpen"; wanted: ShellState.lughMenuOpen
    }
    readonly property Window overview: OverlayWindow {
        shell: shell
        surfaceType: "Overview"; namespace: "lugh-overview"
        order: 6; stateKey: "overviewOpen"; wanted: ShellState.overviewOpen
    }
    readonly property Window customize: OverlayWindow {
        shell: shell
        surfaceType: "Customize"; namespace: "lugh-customize"
        order: 7; stateKey: "customizeOpen"; wanted: ShellState.customizeOpen
        onDemand: true
    }
}
