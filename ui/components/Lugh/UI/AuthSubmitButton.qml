// AuthCapsule's round accent submit button: an arrow, or a spinner while busy.
import QtQuick
import QtQuick.Templates as T

T.Button {
    id: root

    property bool busy: false
    property string tooltip: ""

    width: 32
    height: 32
    focusPolicy: Qt.TabFocus
    hoverEnabled: true
    padding: 0
    scale: down && !Theme.reduceMotion ? 0.92 : 1
    Behavior on scale {
        enabled: !Theme.reduceMotion
        SpringAnimation {
            spring: Theme.snappySpring; damping: Theme.snappyDamping
            mass: Theme.snappyMass; epsilon: 0.0005
        }
    }
    Accessible.role: Accessible.Button
    Accessible.name: tooltip
    Accessible.description: busy ? qsTr("Checking your password")
                          : !enabled ? qsTr("Type your password first") : ""

    background: Rectangle {
        radius: width / 2
        antialiasing: true
        color: root.down ? Qt.tint(Theme.accent, Theme.pressedOverlay)
             : root.hovered ? Qt.tint(Theme.accent, Theme.hoverOverlay) : Theme.accent
        // Waiting for input: dimmed. Authenticating: full, with a spinner.
        opacity: root.enabled || root.busy ? 1 : Theme.disabledOpacity
        Behavior on opacity { NumberAnimation { duration: Theme.dur(Theme.durMicro) } }
        FocusRing { show: root.visualFocus }
    }
    contentItem: Item {
        Icon {
            anchors.centerIn: parent
            name: "arrow-right"
            size: 16
            color: Theme.onAccent
            visible: !root.busy
            opacity: root.enabled ? 1 : 0.6
        }
        Spinner {
            anchors.centerIn: parent
            size: 16
            color: Theme.onAccent
            running: root.busy && root.visible
            visible: root.busy
        }
    }
    Tooltip {
        text: root.busy ? qsTr("Checking your password") : root.tooltip
        visible: root.hovered || root.visualFocus
    }
}
