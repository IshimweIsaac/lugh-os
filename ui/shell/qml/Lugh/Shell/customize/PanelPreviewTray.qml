// PanelPreview's tray: the status icons ShellSettings shows and the clock,
// at the panel's logical size.
import QtQuick
import Lugh.UI
import Lugh.Shell
import "util.js" as U

Row {
    id: tray

    property real panelHeight: 0
    property date now

    spacing: 12

    Row {
        anchors.verticalCenter: parent.verticalCenter
        spacing: 10
        Icon { visible: ShellSettings.trayShowMedia; name: "music"; size: 18; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
        Text { visible: ShellSettings.trayShowKeyboard; text: "EN"; font: Theme.typeLabel; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
        Icon { visible: ShellSettings.trayShowNetwork; name: "wifi"; size: 18; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
        Icon { visible: ShellSettings.trayShowBluetooth; name: "bluetooth"; size: 18; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
        Icon { visible: ShellSettings.trayShowVolume; name: "volume-2"; size: 18; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
        Row {
            visible: ShellSettings.trayShowBattery
            anchors.verticalCenter: parent.verticalCenter
            spacing: 3
            Icon { name: "battery-medium"; size: 18; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
            Text {
                visible: ShellSettings.showBatteryPercent
                text: qsTr("%1%").arg(76)
                font: Theme.typeLabelTnum
                color: Theme.text
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    Column {
        anchors.verticalCenter: parent.verticalCenter
        readonly property bool twoLines: ShellSettings.clockShowDate && tray.panelHeight >= 44
        Text {
            anchors.right: parent.right
            text: U.timeText(tray.now, ShellSettings.clock24h, ShellSettings.clockShowSeconds)
                  + (ShellSettings.clockShowDate && !parent.twoLines
                     ? "  " + Qt.formatDate(tray.now, ShellSettings.clockDateFormat) : "")
            font: Theme.typeLabelTnum
            color: Theme.text
        }
        Text {
            visible: parent.twoLines
            anchors.right: parent.right
            text: Qt.formatDate(tray.now, ShellSettings.clockDateFormat)
            font: Theme.typeCaptionTnum
            color: Theme.textMuted
        }
    }
}
