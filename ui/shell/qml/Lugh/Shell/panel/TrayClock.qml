// The tray's clock: time over date (ShellSettings.clock*), with a badge for
// waiting notifications (an accent dot) or do not disturb (a slashed bell):
// shape, not color alone (the tray's spoken name says it too).
import QtQuick
import Lugh.UI
import Lugh.Shell

Item {
    id: clock

    property bool showDate: true
    readonly property string timeText: {
        const s = ShellSettings.clockShowSeconds;
        const f = ShellSettings.clock24h ? (s ? "HH:mm:ss" : "HH:mm") : (s ? "h:mm:ss AP" : "h:mm AP");
        return Qt.formatTime(Services.clock.now, f);
    }
    readonly property string dateText: Qt.formatDate(Services.clock.now, ShellSettings.clockDateFormat || "ddd d MMM")
    readonly property bool _dnd: Services.notifications.dnd

    implicitWidth: Math.ceil(Math.max(timeLabel.implicitWidth, dateLabel.visible ? dateLabel.implicitWidth : 0))
                   + (badge.visible ? badge.width + 3 : 0)
    implicitHeight: clockCol.implicitHeight
    width: implicitWidth
    height: implicitHeight

    Column {
        id: clockCol
        anchors.right: parent.right
        anchors.rightMargin: badge.visible ? badge.width + 3 : 0
        spacing: -1
        Text {
            id: timeLabel
            anchors.right: parent.right
            text: clock.timeText
            font: Theme.typeLabelTnum
            color: Theme.text
            textFormat: Text.PlainText
            Accessible.ignored: true
        }
        Text {
            id: dateLabel
            anchors.right: parent.right
            visible: ShellSettings.clockShowDate && clock.showDate
            text: clock.dateText
            font: Theme.typeCaption
            color: Theme.textMuted
            textFormat: Text.PlainText
            Accessible.ignored: true
        }
    }
    Item {
        id: badge
        anchors.right: parent.right
        anchors.top: clockCol.top
        anchors.topMargin: 2
        width: clock._dnd ? 12 : 6
        height: width
        visible: Services.notifications.count > 0 || clock._dnd
        Rectangle {
            anchors.fill: parent
            visible: !clock._dnd
            radius: width / 2
            color: Theme.focusRing
            antialiasing: true
        }
        Icon {
            visible: clock._dnd
            name: "bell-off"
            size: 12
            color: Theme.textMuted
        }
    }
}
