// Services.shell: D-Bus API (space.lugh.Shell1 → backend signals → here)
// The compositor's key binds call the D-Bus methods; the backend relays
// them as signals named like these functions.
// Mock bodies run only while no backend is attached (see Services.qml).
import QtQuick
import Lugh.Shell

QtObject {
    required property QtObject root   // the Services singleton

    // True on software rendering / power-saver: surfaces drop glass and
    // long animations (the frame mirrors it into Theme.transparency).
    property bool lowPower: false
    // False when another lugh-shell already owns space.lugh.Shell1 (the host exits).
    property bool primary: true
    property string version: ""
    function setLowPower(on) { lowPower = on; root._call("shell.setLowPower", [on]); }
    function modeApplied(mode) { root._call("shell.modeApplied", [mode]); }
    // space.lugh.Shell1.Lock() from a key bind or script.
    function lockRequested() { root.session.lock(); }
    // Set when ShowLauncher carries a query; the launcher reads and clears it.
    property string pendingQuery: ""
    function showLauncher(query) { pendingQuery = query || ""; ShellState.openLauncher(); }
    function toggleLauncher() { ShellState.toggleLauncher(); }
    function toggleControlCenter() { ShellState.toggleControlCenter(); }
    function toggleNotificationCenter() { ShellState.toggleNotificationCenter(); }
    function toggleLughMenu() { ShellState.toggleLughMenu(); }
    // space.lugh.Shell1.ShowOverview() (Super+Tab) toggles the workspace overview.
    function showOverview() { ShellState.toggleOverview(); }
    // space.lugh.Shell1.FocusPanel() (Super+B): keyboard into the panel.
    function focusPanel() { ShellState.focusPanel(); }
    function closeAll() { ShellState.closeAll(); }
    // Tells the backend the first frame is on screen (prints the CI marker,
    // emits space.lugh.Shell1.Ready).
    function ready() { root._call("shell.ready", []); }
}
