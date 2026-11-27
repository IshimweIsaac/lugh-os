// Services.bluetooth: BlueZ.
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    property bool available: true
    property bool enabled: true
    // roles: address, name, icon (Lucide name), paired, connected, battery (-1 unknown), busy
    property ListModel devices: ListModel {
        ListElement { address: "AC:12:2F:00:11:01"; name: "Keza's Buds"; icon: "headphones"; paired: true; connected: true; battery: 72; busy: false }
        ListElement { address: "AC:12:2F:00:11:02"; name: "MX Keys"; icon: "keyboard"; paired: true; connected: false; battery: -1; busy: false }
        ListElement { address: "AC:12:2F:00:11:03"; name: "Living room speaker"; icon: "speaker"; paired: true; connected: false; battery: -1; busy: false }
    }
    readonly property int connectedCount: { let n = 0; for (let i = 0; i < devices.count; ++i) if (devices.get(i).connected) ++n; return n; }
    function setEnabled(on) { root._call("bluetooth.setEnabled", [on]); enabled = on; if (!on) for (let i = 0; i < devices.count; ++i) devices.setProperty(i, "connected", false); }
    function toggleDevice(address) { if (root._call("bluetooth.toggleDevice", [address])) return;
        for (let i = 0; i < devices.count; ++i)
            if (devices.get(i).address === address) {
                devices.setProperty(i, "connected", !devices.get(i).connected);
                enabledChanged();   // nudge connectedCount
            }
    }
}
