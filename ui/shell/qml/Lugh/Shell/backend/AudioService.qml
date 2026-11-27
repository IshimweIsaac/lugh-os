// Services.audio: PipeWire via pipewire-pulse.
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    property real volume: 0.62                     // 0..1 (1.0 = 100%)
    property bool muted: false
    property real micVolume: 0.8
    property bool micMuted: false
    // roles: devId, name, icon (Lucide), active (bool)
    property ListModel outputs: ListModel {
        ListElement { devId: "alsa.speakers"; name: "Speakers"; icon: "speaker"; active: true }
        ListElement { devId: "bluez.buds"; name: "Keza's Buds"; icon: "headphones"; active: false }
        ListElement { devId: "hdmi.1"; name: "HDMI — LG UltraFine"; icon: "monitor"; active: false }
    }
    // Inputs (microphones). roles: devId, name, icon (Lucide), active (bool)
    property ListModel inputs: ListModel {
        ListElement { devId: "alsa.mic"; name: "Built-in microphone"; icon: "mic"; active: true }
        ListElement { devId: "bluez.buds.mic"; name: "Keza's Buds"; icon: "headphones"; active: false }
    }
    // Per-app playback streams. roles: streamId (int), name, icon (freedesktop
    // app icon name), volume (0..1), muted (bool)
    property ListModel streams: ListModel {
        ListElement { streamId: 41; name: "Firefox"; icon: "firefox"; volume: 0.8; muted: false }
        ListElement { streamId: 57; name: "VLC"; icon: "vlc"; volume: 1.0; muted: false }
    }
    function setMicVolume(v) { micVolume = Math.max(0, Math.min(1, v)); root._call("audio.setMicVolume", [micVolume]); }
    function setInput(devId) {
        if (root._call("audio.setInput", [devId])) return;
        for (let i = 0; i < inputs.count; ++i) inputs.setProperty(i, "active", inputs.get(i).devId === devId);
    }
    function setStreamVolume(streamId, v) {
        v = Math.max(0, Math.min(1, v));
        for (let i = 0; i < streams.count; ++i) if (streams.get(i).streamId === streamId) streams.setProperty(i, "volume", v);
        root._call("audio.setStreamVolume", [streamId, v]);
    }
    function setStreamMuted(streamId, m) {
        for (let i = 0; i < streams.count; ++i) if (streams.get(i).streamId === streamId) streams.setProperty(i, "muted", m);
        root._call("audio.setStreamMuted", [streamId, m]);
    }
    function setVolume(v) { root._call("audio.setVolume", [v]); volume = Math.max(0, Math.min(1, v)); if (volume > 0) muted = false; }
    function setMuted(m) { root._call("audio.setMuted", [m]); muted = m; }
    function setMicMuted(m) { root._call("audio.setMicMuted", [m]); micMuted = m; }
    function setOutput(devId) { if (root._call("audio.setOutput", [devId])) return; for (let i = 0; i < outputs.count; ++i) outputs.setProperty(i, "active", outputs.get(i).devId === devId); }
}
