// The tray's OSD state: on Services.osd.requested, `showing` turns on for
// `timeoutMs` with the kind's icon, label and level; `announce` fires
// (debounced) with the spoken text.
import QtQuick
import Lugh.UI
import Lugh.Shell

QtObject {
    id: osd

    property int timeoutMs: 1200
    property string kind: ""
    property real value: 0
    property bool showing: false
    property bool animate: false   // level glides only between requests

    signal announce(string text)

    readonly property bool isLevel: kind === "volume" || kind === "brightness" || kind === "mic"
    readonly property bool isOn: value >= 0.5
    readonly property bool muted: (kind === "volume" && (Services.audio.muted || value <= 0))
                                  || (kind === "mic" && (Services.audio.micMuted || value <= 0))
    readonly property string iconName: {
        switch (kind) {
        case "volume":
            return muted ? "volume-x" : value < 0.34 ? "volume" : value < 0.67 ? "volume-1" : "volume-2";
        case "brightness": return value < 0.5 ? "sun-dim" : "sun";
        case "mic": return muted ? "mic-off" : "mic";
        case "caps": return isOn ? "arrow-big-up-dash" : "arrow-big-up";
        case "layout": return "keyboard";
        case "airplane": return "plane";
        case "mode": return "layout-dashboard";
        }
        return "";
    }
    readonly property string label: {
        switch (kind) {
        case "volume": return qsTr("Volume");
        case "brightness": return qsTr("Brightness");
        case "mic": return qsTr("Microphone");
        case "caps": return isOn ? qsTr("Caps Lock on") : qsTr("Caps Lock off");
        case "layout": return Services.keyboard.current.toUpperCase();
        case "airplane": return isOn ? qsTr("Airplane mode on") : qsTr("Airplane mode off");
        case "mode": {
            const m = ShellState.mode;
            return qsTr("%1 mode").arg(m.charAt(0).toUpperCase() + m.slice(1));
        }
        }
        return "";
    }
    readonly property string percentText: Math.round(value * 100) + "%"
    readonly property string spoken: isLevel
        ? (muted ? qsTr("%1 muted").arg(label) : label + " " + percentText)
        : kind === "layout" ? qsTr("Keyboard layout %1").arg(label) : label

    function show(k, v) {
        animate = showing && k === kind;
        kind = k;
        value = Math.max(0, Math.min(1.5, Number(v) || 0));
        showing = true;
        _hide.restart();
        _announce.restart();
    }

    readonly property Connections _requests: Connections {
        target: Services.osd
        function onRequested(kind, value) { osd.show(kind, value); }
    }
    readonly property Timer _hide: Timer {
        interval: osd.timeoutMs
        onTriggered: osd.showing = false
    }
    // Debounced, so holding a volume key doesn't flood the screen reader.
    readonly property Timer _announce: Timer {
        interval: 250
        onTriggered: osd.announce(osd.spoken)
    }
}
