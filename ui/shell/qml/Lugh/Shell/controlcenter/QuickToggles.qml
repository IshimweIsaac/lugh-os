// Control center › what each quick-settings tile is: whether this machine
// can show it, its label/icon/state/drawer, and what a tap does. The meta
// reads the services it shows, so a binding on it follows them.
import QtQml
import Lugh.UI
import Lugh.Shell
import "icons.js" as Icons

QtObject {
    id: toggles

    property var cc

    readonly property var known: ["wifi", "bluetooth", "dnd", "nightlight", "airplane",
                                  "powerprofile", "darkmode", "caffeine"]

    function present(id) {
        switch (id) {
        case "wifi": return Services.network.wifiAvailable;
        case "bluetooth": return Services.bluetooth.available;
        case "nightlight": return Services.display.nightLightAvailable;
        case "powerprofile": return Services.power.profiles.length > 0;
        default: return true;
        }
    }
    function _profileName(p) {
        return p === "power-saver" ? qsTr("Power saver") : p === "performance" ? qsTr("Performance") : qsTr("Balanced");
    }
    function meta(id) {
        const net = Services.network, bt = Services.bluetooth, p = Services.power;
        switch (id) {
        case "wifi": {
            const on = net.wifiEnabled;
            return { label: qsTr("Wi-Fi"), icon: Icons.wifi(on, net.connected, net.strength), on: on, drawer: "wifi",
                     sub: !on ? qsTr("Off") : net.connectingSsid !== "" ? qsTr("Connecting…")
                        : net.connected && net.ssid !== "" ? net.ssid : qsTr("Not connected") };
        }
        case "bluetooth": {
            const on = bt.enabled;
            return { label: qsTr("Bluetooth"), icon: on ? "bluetooth" : "bluetooth-off", on: on, drawer: "bluetooth",
                     sub: !on ? qsTr("Off") : bt.connectedCount === 0 ? qsTr("On")
                        : qsTr("%n connected", "", bt.connectedCount) };
        }
        case "dnd": {
            const on = Services.notifications.dnd;
            return { label: qsTr("Do Not Disturb"), icon: on ? "bell-off" : "bell", on: on, drawer: "",
                     sub: on ? qsTr("Silenced") : qsTr("Off") };
        }
        case "nightlight": {
            const on = Services.display.nightLight;
            return { label: qsTr("Night light"), icon: "sunset", on: on, drawer: "",
                     sub: on ? qsTr("Warmer colors") : qsTr("Off") };
        }
        case "airplane": {
            const on = net.airplaneMode;
            return { label: qsTr("Airplane mode"), icon: "plane", on: on, drawer: "", sub: on ? qsTr("On") : qsTr("Off") };
        }
        case "powerprofile":
            return { label: qsTr("Power mode"), icon: Icons.profile(p.profile), on: p.profile !== "balanced",
                     drawer: "power", sub: _profileName(p.profile) };
        case "darkmode":
            return { label: qsTr("Dark mode"), icon: Theme.dark ? "moon" : "sun", on: Theme.dark, drawer: "",
                     sub: Theme.dark ? qsTr("On") : qsTr("Off") };
        case "caffeine": {
            const on = Services.session.idleInhibited;
            return { label: qsTr("Keep awake"), icon: "coffee", on: on, drawer: "",
                     sub: on ? qsTr("Screen stays on") : qsTr("Off") };
        }
        }
        return { label: id, icon: "circle", on: false, drawer: "", sub: "" };
    }
    function toggle(id) {
        const net = Services.network, bt = Services.bluetooth, p = Services.power;
        switch (id) {
        case "wifi": net.setWifiEnabled(!net.wifiEnabled); break;
        case "bluetooth": bt.setEnabled(!bt.enabled); break;
        case "dnd": Services.notifications.setDnd(!Services.notifications.dnd); break;
        case "nightlight": Services.display.setNightLight(!Services.display.nightLight); break;
        case "airplane": net.setAirplaneMode(!net.airplaneMode); break;
        case "powerprofile": {
            const all = p.profiles;
            p.setProfile(all[(all.indexOf(p.profile) + 1) % all.length]);
            break;
        }
        case "darkmode": cc.setDarkAnimated(!Theme.dark); break;
        case "caffeine": Services.session.setIdleInhibit(!Services.session.idleInhibited); break;
        }
    }
}
