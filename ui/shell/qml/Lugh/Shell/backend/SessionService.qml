// Services.session: user, lock/unlock and power actions (logind, PAM).
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick

QtObject {
    required property QtObject root   // the Services singleton

    property string userName: "amara"
    property string realName: "Amara Nkusi"
    property string avatar: ""          // file URL or "" (initials fallback)
    property string hostName: "lugh-laptop"
    property string osVersion: "Lugh 0.1 (Phase 1 preview)"
    property bool locked: false
    property bool canSuspend: true
    property string lastError: ""        // power/logout failures, plain language
    property bool authenticating: false
    // "Keep awake": an idle inhibitor (logind Inhibit "idle") held by the backend.
    property bool idleInhibited: false
    function setIdleInhibit(on) { root._call("session.setIdleInhibit", [on]); idleInhibited = on; }
    property string authError: ""        // plain-language, "" when none
    signal unlocked()

    function lock() { if (root._call("session.lock", [])) return; authError = ""; locked = true; }
    // Async: sets authenticating, then either `locked = false` + unlocked()
    // or authError = "Wrong password. Try again."
    function unlock(password) { if (root._call("session.unlock", [password])) return;
        authenticating = true;
        authError = "";
        _authTimer.password = password;
        _authTimer.restart();
    }
    function logout() { if (root._call("session.logout", [])) return; console.info("[mock] logout"); }
    function restart() { if (root._call("session.restart", [])) return; console.info("[mock] restart"); }
    function shutdown() { if (root._call("session.shutdown", [])) return; console.info("[mock] shutdown"); }
    function suspend() { if (root._call("session.suspend", [])) return; console.info("[mock] suspend"); lock(); }

    property Timer _authTimer: Timer {
        property string password
        interval: 650
        onTriggered: {
            root.session.authenticating = false;
            if (password === "lugh") {
                root.session.locked = false;
                root.session.unlocked();
            } else {
                root.session.authError = qsTr("Wrong password. Try again.");
            }
        }
    }
}
