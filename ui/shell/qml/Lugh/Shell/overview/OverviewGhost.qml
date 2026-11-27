// The window tile that follows the pointer while a window is dragged in the
// overview; accent border while over a drop target.
import QtQuick
import Lugh.UI

Rectangle {
    id: ghost

    property var win: null          // the window row being dragged
    property bool overDrop: false

    visible: win !== null
    width: 132
    height: 84
    radius: Theme.radiusMd
    color: Theme.surface
    border.width: 2
    border.color: overDrop ? Theme.accent : Theme.border
    opacity: 0.94

    Column {
        anchors.centerIn: parent
        width: parent.width - 2 * Theme.space8
        spacing: Theme.space4
        AppIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            size: 32
            iconName: ghost.win ? ghost.win.icon : ""
            fallbackText: ghost.win ? ghost.win.appName : ""
        }
        Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            text: ghost.win ? (ghost.win.title || ghost.win.appName) : ""
            font: Theme.typeCaption
            color: Theme.text
        }
    }
}
