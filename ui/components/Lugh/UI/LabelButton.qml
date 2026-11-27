// Short text button inside an island (the keyboard layout on the lock screen
// and in the greeter). `tooltip` is also the accessible name.
import QtQuick
import QtQuick.Templates as T

T.Button {
    id: root

    property string tooltip

    implicitWidth: Math.max(Theme.hitTarget, label.implicitWidth + Theme.space8 * 2)
    implicitHeight: Theme.hitTarget
    padding: 0
    focusPolicy: Qt.TabFocus
    hoverEnabled: true
    Accessible.role: Accessible.Button
    Accessible.name: tooltip

    background: Rectangle {
        radius: height / 2
        color: root.down ? Theme.pressedOverlay : root.hovered ? Theme.hoverOverlay : "transparent"
        Behavior on color { ColorAnimation { duration: Theme.durMicro } }
        FocusRing { show: root.visualFocus }
    }
    contentItem: Item {
        Text {
            id: label
            anchors.centerIn: parent
            text: root.text
            font: Theme.typeLabel
            color: Theme.text
        }
    }
    Tooltip {
        text: root.tooltip
        visible: root.hovered || root.visualFocus
    }
}
