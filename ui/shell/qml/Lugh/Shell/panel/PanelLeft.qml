// The panel's left group: start button (Lugh mark → Lugh menu; right click →
// Customize), search (→ launcher) and the workspace grid (→ overview; wheel
// and PageUp/PageDown switch workspace). Each part can be hidden in settings.
import QtQuick
import QtQuick.Window
import Lugh.UI
import Lugh.Shell

Row {
    id: group

    required property Item panel     // the Panel (hover, focus and key handlers)
    property int btnH: 32
    property bool floating: false
    readonly property alias startBtn: startBtn
    readonly property alias searchBtn: searchBtn
    readonly property alias wsGrid: wsGrid

    spacing: Theme.space2

    Btn {
        id: startBtn
        objectName: "start"
        visible: ShellSettings.panelShowStart
        label: qsTr("Lugh menu")
        active: ShellState.lughMenuOpen
        Accessible.description: qsTr("About Lugh, settings, lock, log out, restart and shut down; right click to customize the panel")
        onClicked: ShellState.toggleLughMenu()
        onContextRequested: ShellState.openCustomize("panel")

        contentItem: Item {
            implicitWidth: 18
            implicitHeight: 18
            Image {
                // The mark fills ~60% of the SVG box.
                readonly property int box: group.btnH >= 34 ? 30 : 26
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                width: box
                height: box
                source: Theme.dark ? "../bar/assets/lugh-logo-dark.svg" : "../bar/assets/lugh-logo.svg"
                sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
                smooth: true
            }
        }
    }
    Btn {
        id: searchBtn
        objectName: "search"
        visible: ShellSettings.panelShowSearch
        label: qsTr("Search")
        active: ShellState.launcherOpen
        Accessible.description: qsTr("Search apps, files and settings")
        onClicked: ShellState.toggleLauncher(true)
        onContextRequested: group.panel._openPanelMenu(group.x + x + width / 2)
        contentItem: Item {
            implicitWidth: 18
            implicitHeight: 18
            Icon { anchors.centerIn: parent; name: "search"; size: 18; color: Theme.text }
        }
    }
    WorkspaceGrid {
        id: wsGrid
        objectName: "workspaces"
        visible: ShellSettings.panelShowWorkspaces
        height: group.btnH
        radius: group.floating ? height / 2 : Theme.radiusMd
        onContextRequested: ShellState.openCustomize("workspaces")
        onHoveredChanged: group.panel._hover(wsGrid, hovered)
        onActiveFocusChanged: group.panel._focus(wsGrid, activeFocus)
        Keys.onPressed: event => {
            if (event.key === Qt.Key_PageUp || event.key === Qt.Key_PageDown) {
                wsGrid.step(event.key === Qt.Key_PageUp ? -1 : 1);
                event.accepted = true;
            } else group.panel._navKey(event, wsGrid);
        }
    }

    component Btn: PanelButton {
        id: btn
        height: group.btnH
        width: Math.max(height, implicitWidth)
        radius: group.floating ? height / 2 : Theme.radiusMd
        onHoveredChanged: group.panel._hover(btn, hovered)
        onActiveFocusChanged: group.panel._focus(btn, activeFocus)
        Keys.onPressed: event => group.panel._navKey(event, btn)
    }
}
