// Control center › header: big time + long date (ShellSettings.clock24h /
// clockShowSeconds); Customize (→ "quick" page), lock, power (session drawer).
import QtQuick
import Lugh.UI
import Lugh.Shell

Item {
    id: header

    property var cc
    readonly property alias settingsButton: settingsButton
    readonly property alias powerButton: powerButton

    height: 44

    Column {
        x: Theme.space4
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - actions.width - Theme.space8

        Row {
            spacing: Theme.space4
            Accessible.role: Accessible.StaticText
            Accessible.name: Qt.formatTime(Services.clock.now, ShellSettings.clock24h ? "HH:mm" : "h:mm AP")

            Text {
                id: timeText
                text: Qt.formatTime(Services.clock.now,
                                    (ShellSettings.clock24h ? "HH:mm" : "h:mm")
                                    + (ShellSettings.clockShowSeconds ? ":ss" : ""))
                font.family: Theme.fontUi
                font.pixelSize: Theme.typeTitle1.pixelSize
                font.weight: Font.DemiBold
                font.features: { "tnum": 1 }
                color: Theme.text
            }
            Text {
                anchors.baseline: timeText.baseline
                visible: !ShellSettings.clock24h
                text: Qt.formatTime(Services.clock.now, "AP")
                font: Theme.typeLabel
                color: Theme.textMuted
            }
        }
        Text {
            width: parent.width
            text: Services.clock.longDate
            font: Theme.typeCaption
            color: Theme.textMuted
            elide: Text.ElideRight
        }
    }

    Row {
        id: actions
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        spacing: Theme.space2

        IconButton {
            id: settingsButton
            size: 32; iconSize: 16
            iconName: "settings"
            tooltip: qsTr("Customize quick settings")
            onClicked: ShellState.openCustomize("quick")
        }
        IconButton {
            size: 32; iconSize: 16
            iconName: "lock"
            tooltip: qsTr("Lock")
            onClicked: { header.cc.close(); Services.session.lock(); }
        }
        IconButton {
            id: powerButton
            size: 32; iconSize: 16
            iconName: "power"
            tooltip: header.cc.drawer === "session" ? qsTr("Hide power options") : qsTr("Power options")
            checkable: true
            checked: header.cc.drawer === "session"
            onClicked: {
                const viaKeyboard = visualFocus;
                if (header.cc.drawer === "session") header.cc.back(viaKeyboard);
                else header.cc.openPage("session", viaKeyboard);
                checked = Qt.binding(() => header.cc.drawer === "session");
            }
        }
    }
}
