// Notification center top: the long date and ISO week, the month calendar,
// and the "Notifications" row (count, Clear, Do Not Disturb).
import QtQuick
import Lugh.UI
import Lugh.Shell
import "notify.js" as N

Column {
    id: top

    property color fill

    spacing: Theme.space8

    Item {
        width: parent.width
        height: 26
        Text {
            id: dateText
            x: Theme.space8
            width: Math.min(implicitWidth, parent.width - x - weekText.width - Theme.space16)
            anchors.verticalCenter: parent.verticalCenter
            text: Services.clock.longDate
            font: Theme.typeTitle3
            color: Theme.text
            elide: Text.ElideRight
            Accessible.role: Accessible.Heading
        }
        Text {
            id: weekText
            anchors.right: parent.right
            anchors.rightMargin: Theme.space8
            anchors.baseline: dateText.baseline
            text: qsTr("Week %1 · %2").arg(N.isoWeek(new Date(calendar._year, calendar._month, calendar.todayKey % 100)))
                                      .arg(calendar._year)
            font: Theme.typeCaptionTnum
            color: Theme.textMuted
        }
    }

    MonthCalendar {
        id: calendar
        width: parent.width
        fill: top.fill
    }

    Item {
        width: parent.width
        height: 32
        Text {
            id: heading
            x: Theme.space8
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Notifications")
            font: Theme.typeLabel
            color: Theme.text
            Accessible.role: Accessible.Heading
        }
        Badge {
            anchors.left: heading.right
            anchors.leftMargin: Theme.space8
            anchors.verticalCenter: parent.verticalCenter
            visible: Services.notifications.count > 0
            text: Services.notifications.count > 99 ? "99+" : String(Services.notifications.count)
            tone: "neutral"
        }
        Button {
            id: clearBtn
            anchors.right: dnd.left
            anchors.rightMargin: Theme.space4
            anchors.verticalCenter: parent.verticalCenter
            visible: Services.notifications.count > 0
            text: qsTr("Clear")
            size: "sm"
            variant: "ghost"
            Accessible.name: qsTr("Clear all notifications")
            onClicked: Services.notifications.clearAll()
        }
        IconToggle {
            id: dnd
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            size: 30
            iconName: "moon"
            checkedIconName: "bell-off"
            label: qsTr("Do Not Disturb")
            stateText: checked ? qsTr("only urgent notifications pop up") : ""
            checked: Services.notifications.dnd
            onToggled: {
                Services.notifications.setDnd(checked);
                checked = Qt.binding(() => Services.notifications.dnd);
            }
        }
    }
}
