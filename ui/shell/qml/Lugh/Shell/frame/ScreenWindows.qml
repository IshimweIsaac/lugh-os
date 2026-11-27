// The windows every screen gets (main.qml's Instantiator delegate, one per
// output name): LockScreen, Wallpaper and the bottom Panel.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import Lugh.UI
import Lugh.Shell

QtObject {
    id: perScreen
    required property QtObject shell
    required property string name
    required property bool primary
    // Re-evaluated when the screen list changes (hot-plug); its
    // width/height notify on resolution, scale and rotation changes.
    readonly property var screenInfo: shell.screenNamed(name)
    readonly property int screenWidth: screenInfo ? screenInfo.width : 0
    readonly property int screenHeight: screenInfo ? screenInfo.height : 0
    // Window x/y at the output's origin: Qt re-assigns a window to the
    // screen its geometry lies on when it is shown, so at (0, 0) every
    // per-screen window (and its layer surface) went to the first
    // output. The compositor ignores the position otherwise.
    readonly property int screenX: screenInfo ? screenInfo.virtualX : 0
    readonly property int screenY: screenInfo ? screenInfo.virtualY : 0
    // The focused output (Services.wm.activeOutput); "" or a name no
    // screen has → the primary one.
    readonly property bool active: {
        const a = Services.wm.activeOutput;
        return a !== "" && shell.screenNamed(a) !== null ? a === name : primary;
    }

    // Lock screen, declared first so a restart while locked maps it
    // before anything else. GAP: production must use
    // ext-session-lock-v1 (ui/shell/README.md); this overlay is not a
    // secure lock (a crash unlocks).
    readonly property Window lock: OverlayWindow {
        id: lockWin
        shell: perScreen.shell
        surfaceType: "LockScreen"
        namespace: "lugh-lock"
        onActiveScreen: false
        activateOnShow: perScreen.primary
        screen: perScreen.screenInfo
        x: perScreen.screenX
        y: perScreen.screenY
        width: perScreen.screenWidth
        height: perScreen.screenHeight
        // Synchronously when locked at start, else lazily (deferred).
        deferred: !perScreen.shell.startLocked
        load: perScreen.shell.startLocked
        order: 5
        wanted: Services.session.locked
        Connections {
            target: lockWin
            enabled: perScreen.shell.startLocked && !perScreen.shell.lockFrame
            function onFrameSwapped() { perScreen.shell.lockFrame = true; }
        }
    }

    readonly property Window wallpaper: LayerWindow {
        id: wallWin
        shell: perScreen.shell
        surfaceType: "Wallpaper"
        namespace: "lugh-wallpaper"
        load: perScreen.shell.desktopGate
        screen: perScreen.screenInfo
        x: perScreen.screenX
        y: perScreen.screenY
        width: perScreen.screenWidth
        height: perScreen.screenHeight
        visible: surface !== null
        LayerShell.Window.layer: LayerShell.Window.LayerBackground
        LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
                                   | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
        Binding { target: wallWin.surface; when: wallWin.surface !== null; property: "dark"; value: Theme.dark }
    }

    // The bottom Panel. Namespace "lugh-dock": Hyprland layer rules
    // and the usable-area code key on it.
    readonly property Window panel: LayerWindow {
        id: panelWin
        shell: perScreen.shell
        surfaceType: "Panel"
        namespace: "lugh-dock"
        load: perScreen.shell.desktopGate
        screen: perScreen.screenInfo
        x: perScreen.screenX
        y: perScreen.screenY + perScreen.screenHeight - height
        width: perScreen.screenWidth
        height: Math.max(1, surfaceImplicitHeight)
        visible: surface !== null
        LayerShell.Window.layer: LayerShell.Window.LayerTop
        LayerShell.Window.anchors: LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft
                                   | LayerShell.Window.AnchorRight
        LayerShell.Window.exclusionZone: surface && surface.exclusiveZone !== undefined ? surface.exclusiveZone : 0
        // Keyboard mode (Super+B): exclusive, so the panel gets the
        // keyboard without a click and keeps it until it lets go
        // (the compositor then refocuses the previous window). A
        // context menu opened with the pointer: on demand.
        readonly property bool keyboardMode: surface !== null && surface.keyboardMode === true
        LayerShell.Window.keyboardInteractivity: keyboardMode ? LayerShell.Window.KeyboardInteractivityExclusive
                                                 : surface && surface.menuOpen
                                                 ? LayerShell.Window.KeyboardInteractivityOnDemand
                                                 : LayerShell.Window.KeyboardInteractivityNone
        onKeyboardModeChanged: if (keyboardMode) requestActivate()
        // Whole window while a menu is open (outside click closes it),
        // else only the visible panel (and its toast).
        inputRects: !surface ? null
            : surface.menuOpen ? [Qt.rect(0, 0, width, height)]
            : surface.inputRects ? surface.inputRects : [surface.inputRect]
        // Output-local coordinates for ShellState; only the panel on
        // the active output publishes (and answers Super+B).
        Binding { target: panelWin.surface; when: panelWin.surface !== null; property: "screenHeight"; value: perScreen.screenHeight }
        Binding { target: panelWin.surface; when: panelWin.surface !== null; property: "publish"; value: perScreen.active }
        Connections {
            target: panelWin
            enabled: !perScreen.shell.firstFrame
            function onFrameSwapped() { perScreen.shell._barFrame(); }
        }
    }
}
