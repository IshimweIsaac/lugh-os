// Services.network: NetworkManager.
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    property bool wifiAvailable: true
    property bool wifiEnabled: true
    property bool airplaneMode: false
    property bool wired: false
    property bool connected: true
    property string ssid: "Kigali Heights 5G"
    property int strength: 78                      // 0-100
    property bool scanning: false
    property string connectingSsid: ""             // "" when idle
    property string lastError: ""                  // plain language, "" when none
    // roles: ssid, strength (0-100), secure (bool), known (bool), connected (bool)
    property ListModel networks: ListModel {
        ListElement { ssid: "Kigali Heights 5G"; strength: 78; secure: true; known: true; connected: true }
        ListElement { ssid: "Lugh Studio"; strength: 64; secure: true; known: true; connected: false }
        ListElement { ssid: "CafeNeo Guest"; strength: 41; secure: false; known: false; connected: false }
        ListElement { ssid: "MTN-Fiber-2F"; strength: 22; secure: true; known: false; connected: false }
    }
    function setWifiEnabled(on) { root._call("network.setWifiEnabled", [on]); wifiEnabled = on; connected = on && ssid !== ""; if (on) rescan(); }
    // Airplane mode turns Wi-Fi and Bluetooth off (rfkill); leaving it restores them.
    function setAirplaneMode(on) {
        airplaneMode = on;
        if (root._call("network.setAirplaneMode", [on])) return;
        if (on) { setWifiEnabled(false); root.bluetooth.setEnabled(false); }
    }
    function rescan() { if (root._call("network.rescan", [])) return; scanning = true; _scanTimer.restart(); }
    // Async. On failure sets lastError = "Couldn't connect to <ssid>. Wrong password?"
    function connectTo(ssid, password) { if (root._call("network.connectTo", [ssid, password])) return;
        lastError = ""; connectingSsid = ssid;
        _connectTimer.password = password || ""; _connectTimer.restart();
    }
    function disconnect() { if (root._call("network.disconnect", [])) return;
        for (let i = 0; i < networks.count; ++i) networks.setProperty(i, "connected", false);
        connected = false; ssid = "";
    }
    property Timer _scanTimer: Timer { interval: 1400; onTriggered: root.network.scanning = false }
    property Timer _connectTimer: Timer {
        property string password
        interval: 1200
        onTriggered: {
            const n = root.network;
            if (password === "wrong") {
                n.lastError = qsTr("Couldn't connect to %1. Wrong password?").arg(n.connectingSsid);
            } else {
                for (let i = 0; i < n.networks.count; ++i) {
                    const hit = n.networks.get(i).ssid === n.connectingSsid;
                    n.networks.setProperty(i, "connected", hit);
                    if (hit) { n.networks.setProperty(i, "known", true); n.strength = n.networks.get(i).strength; }
                }
                n.ssid = n.connectingSsid; n.connected = true;
            }
            n.connectingSsid = "";
        }
    }
}
