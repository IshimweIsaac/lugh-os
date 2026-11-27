// Greeter, bottom right: session picker, keyboard layout + accessibility
// menu, restart / shut down.
import QtQuick
import QtQuick.Templates as T
import Lugh.UI

Row {
    id: root

    required property QtObject backend
    property var sessions: []
    property int sessionIndex: 0
    property var currentSession: null

    signal sessionChosen(int index)
    // "reboot" or "poweroff": the host asks for confirmation.
    signal powerRequested(string action)
    // A menu closed or the layout switched: the host refocuses the password.
    signal dismissed()

    spacing: Theme.space8

    Island {
        id: sessionIsland
        visible: root.sessions.length > 1
        animateWidth: false
        focusPolicy: Qt.TabFocus
        active: sessionMenu.visible
        text: qsTr("Session: %1. Change session").arg(root.currentSession ? root.currentSession.name : "")
        onClicked: sessionMenu.open()

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: "monitor"
            size: 16
            color: Theme.text
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, 160)
            elide: Text.ElideRight
            text: root.currentSession ? root.currentSession.name : ""
            font: Theme.typeLabel
            color: Theme.text
            Accessible.ignored: true
        }
        Menu {
            id: sessionMenu
            x: -sessionIsland.leftPadding
            y: -height - Theme.space8 - 2
            transformOrigin: T.Popup.BottomLeft
            onClosed: root.dismissed()
            Repeater {
                model: root.sessions
                delegate: MenuItem {
                    required property var modelData
                    required property int index
                    text: modelData.name
                    checkable: true
                    checked: index === root.sessionIndex
                    onTriggered: root.sessionChosen(index)
                }
            }
        }
        Tooltip {
            text: qsTr("Session")
            visible: (sessionIsland.hovered || sessionIsland.visualFocus) && !sessionMenu.visible
        }
    }

    Island {
        interactive: false
        animateWidth: false
        padding: Theme.space2
        spacing: 0
        text: qsTr("Keyboard and accessibility")

        LabelButton {
            anchors.verticalCenter: parent.verticalCenter
            visible: (root.backend.layouts || []).length > 1
            text: String(root.backend.layout).toUpperCase()
            tooltip: qsTr("Keyboard layout %1. Switch layout").arg(text)
            onClicked: { root.backend.nextLayout(); root.dismissed(); }
        }
        IconButton {
            id: a11yButton
            anchors.verticalCenter: parent.verticalCenter
            iconName: "person-standing"
            iconSize: 16
            tooltip: qsTr("Accessibility")
            focusPolicy: Qt.TabFocus
            checked: a11yMenu.visible
            onClicked: a11yMenu.open()

            Menu {
                id: a11yMenu
                x: a11yButton.width - width
                y: -height - Theme.space8 - 2
                transformOrigin: T.Popup.BottomRight
                MenuItem {
                    text: qsTr("Screen reader"); checkable: true
                    checked: root.backend.screenReader
                    onTriggered: root.backend.screenReader = !root.backend.screenReader
                }
                MenuItem {
                    text: qsTr("On-screen keyboard"); checkable: true
                    checked: root.backend.onScreenKeyboard
                    onTriggered: root.backend.onScreenKeyboard = !root.backend.onScreenKeyboard
                }
                MenuItem {
                    text: qsTr("Large text"); checkable: true
                    checked: root.backend.largeText
                    onTriggered: root.backend.largeText = !root.backend.largeText
                }
                MenuItem {
                    text: qsTr("High contrast"); checkable: true
                    checked: root.backend.highContrast
                    onTriggered: root.backend.highContrast = !root.backend.highContrast
                }
            }
        }
    }

    Island {
        interactive: false
        animateWidth: false
        padding: Theme.space2
        spacing: 0
        visible: root.backend.canReboot || root.backend.canPowerOff
        text: qsTr("Power")

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.backend.canReboot
            iconName: "rotate-ccw"
            iconSize: 16
            tooltip: qsTr("Restart")
            focusPolicy: Qt.TabFocus
            onClicked: root.powerRequested("reboot")
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.backend.canPowerOff
            iconName: "power"
            iconSize: 16
            tooltip: qsTr("Shut down")
            focusPolicy: Qt.TabFocus
            onClicked: root.powerRequested("poweroff")
        }
    }
}
