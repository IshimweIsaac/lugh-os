// Notification center group header: app icon, name, count, show all /
// fewer, clear the group.
import QtQuick
import Lugh.UI

Item {
    id: header

    property string appName
    property string appIcon
    property int count: 0
    property bool collapsible: false
    property bool open: false
    property bool first: false

    signal toggleRequested()
    signal clearRequested()

    implicitHeight: (first ? 0 : Theme.space8) + 28
    Item {
        anchors.bottom: parent.bottom
        width: parent.width
        height: 28
        AppIcon {
            id: groupIcon
            x: Theme.space8
            anchors.verticalCenter: parent.verticalCenter
            iconName: header.appIcon
            fallbackText: header.appName
            size: 16
        }
        Text {
            id: groupName
            anchors.left: groupIcon.right
            anchors.leftMargin: Theme.space8
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width - x - 96)
            text: header.appName
            font: Theme.typeCaption
            color: Theme.textMuted
            elide: Text.ElideRight
            Accessible.role: Accessible.Heading
        }
        Text {
            anchors.left: groupName.right
            anchors.leftMargin: Theme.space4
            anchors.verticalCenter: parent.verticalCenter
            visible: header.count > 1
            text: "· " + header.count
            font: Theme.typeCaptionTnum
            color: Theme.textMuted
            Accessible.name: qsTr("%n notification(s)", "", header.count)
        }
        IconButton {
            anchors.right: clearGroupBtn.left
            anchors.verticalCenter: parent.verticalCenter
            visible: header.collapsible
            iconName: header.open ? "chevron-up" : "chevron-down"
            size: 24
            iconSize: 14
            tooltip: header.open ? qsTr("Show fewer %1 notifications").arg(header.appName)
                               : qsTr("Show all %1 %2 notifications").arg(header.count).arg(header.appName)
            onClicked: header.toggleRequested()
        }
        IconButton {
            id: clearGroupBtn
            anchors.right: parent.right
            anchors.rightMargin: Theme.space4
            anchors.verticalCenter: parent.verticalCenter
            iconName: "x"
            size: 24
            iconSize: 14
            tooltip: qsTr("Clear %1 notifications").arg(header.appName)
            onClicked: header.clearRequested()
        }
    }
}
