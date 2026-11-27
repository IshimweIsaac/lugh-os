// Services: everything the shell reads from or asks of the system, behind one
// QML-facing API. This file is the **mock** backend used by the preview, the
// demos and QML tests: plausible data, simulated delays and failures.
//
// Contract (docs/specs/shell-bridge.md): the Rust core (crates/lugh-shell-core,
// `services::*`) keeps a state object per service with exactly these property
// and model-role names, and handles exactly these functions. When a backend is
// attached (`Services.attach(backend)`), every function call is forwarded to it
// and its patches/signals are applied here; with no backend the mock bodies
// below run instead. Surfaces must only use what is declared here; if a surface
// needs more, add it here (mock + comment) so the Rust side implements it.
//
// The bigger services live in backend/<Name>Service.qml (each gets `root`,
// this singleton, to forward calls); the small ones stay below.
//
// Dev conveniences in the mock:
//   - Wi-Fi password "wrong" fails; anything else connects after ~1.2 s.
//   - Lock screen / greeter password "lugh" succeeds; anything else fails.
//   - Services.notifications.notify(...) posts a notification.
pragma Singleton
import QtQuick
import Lugh.UI
import "backend"
import "backend/bridge.js" as Bridge

QtObject {
    id: services

    // ---- backend bridge ----------------------------------------------------
    // A backend is any object with `call(method: string, argsJson: string)` and
    // a signal `event(json: string)`: the cxx-qt `LughBackend` in production,
    // `backend/WsBackend.qml` against lugh-shell-devd in development.
    property var backend: null
    readonly property bool live: backend !== null
    // ListModel key roles (rows are matched by key so delegates survive updates).
    readonly property var _keys: ({
        "wm.workspaces": "wsId", "wm.toplevels": "winId", "apps.installed": "appId", "apps.dock": "appId",
        "launcher.recent": "appId", "notifications.popups": "nid", "notifications.history": "nid",
        "network.networks": "ssid", "bluetooth.devices": "address", "audio.outputs": "devId",
        "audio.inputs": "devId", "audio.streams": "streamId"
    })

    // Forwards a call to the backend. Returns false when running on the mock.
    function _call(method, args) {
        if (!backend) return false;
        backend.call(method, JSON.stringify(args || []));
        return true;
    }
    // Switches from mock data to a live backend: clears every model, then asks
    // for a snapshot (answered with a {"t":"snapshot"} event).
    function attach(b) {
        if (!b) return;
        Bridge.clearModels(services);
        launcher.query = "";
        launcher.resultsQuery = "";
        backend = b;
        b.event.connect(_onEvent);
        b.call("core.snapshot", "[]");
    }
    function _onEvent(json) { Bridge.onEvent(services, Theme, json); }

    property QtObject session: SessionService { root: services }

    // ---- clock ------------------------------------------------------------
    // `now` ticks once a second, aligned to the wall clock.
    property QtObject clock: QtObject {
        property date now: new Date()
        property bool use24h: true
        readonly property string time: Qt.formatTime(now, use24h ? "HH:mm" : "h:mm AP")
        readonly property string date: Qt.formatDate(now, "ddd d MMM")
        readonly property string longDate: Qt.formatDate(now, "dddd, d MMMM")
        property Timer _tick: Timer {
            interval: 1000 - (new Date()).getMilliseconds()
            running: true
            repeat: true
            onTriggered: { services.clock.now = new Date(); interval = 1000; }
        }
    }

    property QtObject wm: WmService { root: services }
    property QtObject apps: AppsService { root: services }
    property QtObject launcher: LauncherService { root: services }
    property QtObject notifications: NotificationsService { root: services }

    // ---- trash (gio / XDG trash spec) -------------------------------------
    property QtObject trash: QtObject {
        property bool full: true
        function refresh() { services._call("trash.refresh", []); }
        function open() { if (services._call("trash.open", [])) return; console.info("[mock] open trash"); }
        function empty() { if (services._call("trash.empty", [])) return; full = false; }
    }

    property QtObject network: NetworkService { root: services }
    property QtObject bluetooth: BluetoothService { root: services }
    property QtObject audio: AudioService { root: services }

    // ---- display (logind SetBrightness) -----------------------------------
    property QtObject display: QtObject {
        property bool brightnessAvailable: true
        property real brightness: 0.7                  // 0..1
        property bool nightLight: false
        property bool nightLightAvailable: true      // false ⇒ hide the toggle
        // Re-read the brightness after an external change (brightness keys).
        function refresh() { services._call("display.refresh", []); }
        function setBrightness(v) { services._call("display.setBrightness", [v]); brightness = Math.max(0.05, Math.min(1, v)); }
        function setNightLight(on) { services._call("display.setNightLight", [on]); nightLight = on; }
    }

    // ---- power (UPower + power-profiles-daemon) ---------------------------
    property QtObject power: QtObject {
        property bool hasBattery: true
        property int batteryPercent: 64
        property bool charging: false
        property string timeRemaining: "3 h 40 min"   // "" when unknown
        property string profile: "balanced"            // power-saver | balanced | performance
        property var profiles: ["power-saver", "balanced", "performance"]   // [] ⇒ hide the toggle
        function setProfile(p) { services._call("power.setProfile", [p]); profile = p; }
    }

    // ---- media (MPRIS) ----------------------------------------------------
    property QtObject media: QtObject {
        property bool hasPlayer: true
        property string player: "VLC"
        property string title: "Umuhanzi w'Ijuru"
        property string artist: "Meddy"
        property string artUrl: ""
        property bool playing: true
        property real position: 0.34                   // 0..1
        function playPause() { services._call("media.playPause", []); playing = !playing; }
        function next() { if (services._call("media.next", [])) return; console.info("[mock] media next"); }
        function previous() { if (services._call("media.previous", [])) return; console.info("[mock] media previous"); }
    }

    // ---- keyboard ---------------------------------------------------------
    property QtObject keyboard: QtObject {
        property var layouts: ["us", "fr"]
        property string current: "us"
        property bool capsLock: false
        function refresh() { services._call("keyboard.refresh", []); }
        function next() { services._call("keyboard.next", []); const i = layouts.indexOf(current); current = layouts[(i + 1) % layouts.length]; }
    }

    // ---- appearance (lugh-settingsd; the mock writes Theme directly) -------
    property QtObject appearance: QtObject {
        readonly property bool dark: Theme.dark
        readonly property string accent: Theme.accentName
        property string wallpaperLight: ""   // set by the frame from branding/wallpapers
        property string wallpaperDark: ""
        // Bundled art dir (file URL ending in "/"); "" = /usr/share/backgrounds/lugh/.
        // The preview/qml-check set it to the repo's branding/wallpapers/ when
        // lugh-branding isn't installed, so Wallpaper never probes a missing path.
        property string wallpaperDir: ""
        property string iconTheme: "Papirus"
        function setReduceMotion(on) { Theme.reduceMotion = on; services._call("appearance.setReduceMotion", [on]); }
        function setTransparency(on) { Theme.transparency = on; services._call("appearance.setTransparency", [on]); }
        function setWallpaper(light, dark) {
            if (services._call("appearance.setWallpaper", [light, dark])) return;
            wallpaperLight = light; wallpaperDark = dark;
        }
        function reload() { services._call("appearance.reload", []); }
        function setDark(on) { services._call("appearance.setDark", [on]); Theme.dark = on; }
        function setAccent(name) { services._call("appearance.setAccent", [name]); Theme.accentName = name; }
    }

    // ---- OSD requests (media keys → compositor bind → space.lugh.Shell1.ShowOSD)
    property QtObject osd: QtObject {
        // kind: "volume" | "brightness" | "mic" | "caps" | "layout" | "airplane"
        // value: 0..1 for sliders; for toggles 1 = on, 0 = off; ignored for layout.
        signal requested(string kind, real value)
        function show(kind, value) { requested(kind, value); }
    }

    property QtObject shell: ShellService { root: services }
}
