// Drives Theme from ShellSettings for main.qml, and forces glass off and
// reduced motion on while Services.shell.lowPower is set.
//
// Dev flags: --dark, --accent <name>, --reduce-motion. With --dev-config
// they were written into ShellSettings at start (throwaway config) and the
// user may change them in Customize; without, they win for the run.
import QtQuick
import Lugh.UI
import Lugh.Shell

QtObject {
    id: sync
    required property var args
    readonly property bool devConfig: args.indexOf("--dev-config") >= 0
    readonly property bool _flagDark: !devConfig && args.indexOf("--dark") >= 0
    readonly property string _flagAccent: {
        const i = args.indexOf("--accent");
        return !devConfig && i >= 0 && i + 1 < args.length ? args[i + 1] : "";
    }
    readonly property bool _flagReduce: !devConfig && args.indexOf("--reduce-motion") >= 0

    function applySettings() {
        Theme.dark = _flagDark || ShellSettings.dark;
        Theme.accentName = _flagAccent !== "" ? _flagAccent : ShellSettings.accent;
        if ("animationScale" in Theme) Theme.animationScale = ShellSettings.animationScale;
        const transparency = ShellSettings.transparency;
        const reduce = _flagReduce || ShellSettings.reduceMotion;
        if (_lowPowerOn) {
            // Recorded, shown when low power clears.
            _userTransparency = transparency;
            _userReduceMotion = reduce;
        } else {
            Theme.transparency = transparency;
            Theme.reduceMotion = reduce;
        }
    }
    readonly property Connections _settingsWatch: Connections {
        target: ShellSettings
        function onDarkChanged() { sync.applySettings(); }
        function onAccentChanged() { sync.applySettings(); }
        function onTransparencyChanged() { sync.applySettings(); }
        function onReduceMotionChanged() { sync.applySettings(); }
        function onAnimationScaleChanged() { sync.applySettings(); }
    }

    // Low power: the user's own values are kept and come back when it
    // clears; a change that arrives meanwhile is recorded, not shown.
    property bool _lowPowerOn: false
    property bool _userTransparency: true
    property bool _userReduceMotion: false
    function applyLowPower() {
        const on = Services.shell.lowPower === true;
        if (on === _lowPowerOn) return;
        if (on) {
            _userTransparency = Theme.transparency;
            _userReduceMotion = Theme.reduceMotion;
            _lowPowerOn = true;
            Theme.transparency = false;
            Theme.reduceMotion = true;
        } else {
            _lowPowerOn = false;
            Theme.transparency = _userTransparency;
            Theme.reduceMotion = _userReduceMotion;
        }
    }
    readonly property Connections _lowPowerWatch: Connections {
        target: Services.shell
        function onLowPowerChanged() { sync.applyLowPower(); }
    }
    readonly property Connections _themeWatch: Connections {
        target: Theme
        enabled: sync._lowPowerOn
        function onTransparencyChanged() {
            if (Theme.transparency) { sync._userTransparency = true; Theme.transparency = false; }
        }
        function onReduceMotionChanged() {
            if (!Theme.reduceMotion) { sync._userReduceMotion = false; Theme.reduceMotion = true; }
        }
    }
}
