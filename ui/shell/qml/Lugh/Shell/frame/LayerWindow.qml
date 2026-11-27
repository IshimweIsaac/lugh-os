// A transparent layer-shell window holding one Lugh.Shell surface (main.qml).
// `pad*` are transparent margins between the window edge and the surface.
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import Lugh.Shell

Window {
    id: lw
    // The main.qml root: surface(), start-up stage, idle-report counters.
    required property QtObject shell
    required property string surfaceType
    required property string namespace
    property bool onActiveScreen: false
    property int padTop: 0
    property int padRight: 0
    // Synchronous windows load when `load` is true. Deferred ones load
    // asynchronously after the first frame, when it is their turn
    // (`order`) or as soon as they are `wanted`, and stay loaded.
    property bool load: true
    property bool deferred: false
    property int order: 0
    property bool wanted: false
    // Never preloaded: created on its first open only (rarely used and
    // heavy, e.g. Customize). Its stage passes at once.
    property bool onDemand: false
    // ShellState flag that opens this overlay ("launcherOpen", …); lets
    // a request made before the surface loaded be replayed (below).
    property string stateKey: ""
    property bool _latched: false
    property bool _replay: false
    readonly property bool _turn: deferred && shell.firstFrame
                                  && (wanted || (!shell.lazyOverlays && !onDemand && shell.stage >= order))
    // Deferred / from a signal handler, never from inside a binding
    // update: _openWhenLoaded writes the ShellState flag `wanted` reads.
    on_TurnChanged: if (_turn) {
        if (wanted && stateKey !== "") Qt.callLater(lw._openWhenLoaded);
        else _latched = true;
    }
    function _onStateChanged() {
        if (ShellState[stateKey] && _latched && loader.status !== Loader.Ready) _openWhenLoaded();
    }
    // Asked for before the surface is Ready: take the request back, load
    // synchronously (the surface is created closed), then ask again on
    // the next turn of the event loop. The surface's open animation then
    // starts from a complete, laid-out surface, exactly like a preloaded
    // one, instead of being created already open mid-animation.
    function _openWhenLoaded() {
        if (loader.status === Loader.Ready || stateKey === "" || _replay
            || shell.surface(surfaceType) === null || !(stateKey in ShellState)) {
            _latched = true;
            return;
        }
        const key = stateKey;
        _replay = true;
        ShellState[key] = false;
        _latched = true;   // with _replay set the Loader loads synchronously
        Qt.callLater(() => { lw._replay = false; ShellState[key] = true; });
    }
    readonly property Item surface: loader.item as Item
    readonly property real surfaceImplicitWidth: surface ? surface.implicitWidth : 0
    readonly property real surfaceImplicitHeight: surface ? surface.implicitHeight : 0
    // Input region in window coordinates; null = the whole window.
    property var inputRects: null
    property int frames: 0

    color: "transparent"
    flags: Qt.FramelessWindowHint
    title: namespace
    LayerShell.Window.scope: namespace
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone

    Loader {
        id: loader
        x: 0
        y: lw.padTop
        width: lw.width - lw.padRight
        height: lw.height - lw.padTop
        focus: true
        active: lw.deferred ? lw._latched : lw.load
        // An overlay asked for before its turn is needed now.
        // (Overlays with a stateKey are replayed instead, see above.)
        asynchronous: lw.deferred && !lw._replay && !(lw.wanted && lw.stateKey === "")
        sourceComponent: lw.shell.surface(lw.surfaceType)
    }
    // Its turn and loaded, failed or absent: let the next one load.
    readonly property bool _done: deferred && shell.firstFrame && !shell.lazyOverlays && shell.stage === order
                                  && (onDemand || loader.status === Loader.Ready || loader.status === Loader.Error
                                      || shell.surface(surfaceType) === null)
    on_DoneChanged: if (_done) shell._stageStep.start()

    // Input mask, at most once per frame (the tray width animates).
    function _applyMask() {
        if (shell.hasNative && visible && inputRects !== null) LughNative.setInputRegion(lw, inputRects);
    }
    Timer { id: maskTimer; interval: 16; onTriggered: lw._applyMask() }
    onInputRectsChanged: if (shell.hasNative && visible) maskTimer.start()
    onVisibleChanged: if (visible) _applyMask()

    Connections {
        target: lw
        enabled: lw.shell.counting
        function onFrameSwapped() { lw.frames += 1; }
    }
    Component.onCompleted: {
        if (stateKey !== "" && (stateKey + "Changed") in ShellState)
            ShellState[stateKey + "Changed"].connect(lw._onStateChanged);
        if (onActiveScreen) shell.placeOnActiveScreen(LayerShell.Window);
        shell._windows.push(lw);
    }
    Component.onDestruction: {
        const i = shell._windows.indexOf(lw);
        if (i >= 0) shell._windows.splice(i, 1);
    }
}
