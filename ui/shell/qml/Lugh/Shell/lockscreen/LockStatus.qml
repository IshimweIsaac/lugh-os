// Lock screen, bottom right: notification count (never content), keyboard
// layout, battery, and sleep.
import QtQuick
import Lugh.UI
import Lugh.Shell

Row {
    id: root

    // Any click here (the host restarts its idle countdown).
    signal activity()
    // The keyboard layout was switched (the host refocuses the field).
    signal layoutSwitched()

    spacing: Theme.space8

    Island {
        interactive: false
        animateWidth: false
        visible: notifItem.visible || layoutButton.visible || batteryItem.visible
        leftPadding: notifItem.visible || !layoutButton.visible ? Theme.space12 : Theme.space2
        rightPadding: batteryItem.visible || !layoutButton.visible ? Theme.space12 : Theme.space2
        spacing: Theme.space8
        text: qsTr("Status")

        StatusItem {
            id: notifItem
            visible: Services.notifications.count > 0
            iconName: "bell"
            text: Services.notifications.count > 99 ? "99+" : String(Services.notifications.count)
            label: Services.notifications.count === 1 ? qsTr("1 notification")
                   : qsTr("%1 notifications").arg(Services.notifications.count)
        }
        LabelButton {
            id: layoutButton
            anchors.verticalCenter: parent.verticalCenter
            visible: Services.keyboard.layouts.length > 1
            text: Services.keyboard.current.toUpperCase()
            tooltip: qsTr("Keyboard layout %1. Switch layout").arg(text)
            onClicked: { root.activity(); Services.keyboard.next(); root.layoutSwitched(); }
        }
        StatusItem {
            id: batteryItem
            visible: Services.power.hasBattery
            iconName: {
                const p = Services.power;
                if (p.charging) return "battery-charging";
                if (p.batteryPercent >= 85) return "battery-full";
                if (p.batteryPercent >= 40) return "battery-medium";
                if (p.batteryPercent >= 15) return "battery-low";
                return "battery-warning";
            }
            iconColor: !Services.power.charging && Services.power.batteryPercent < 15 ? Theme.danger : Theme.text
            text: Services.power.batteryPercent + "%"
            label: Services.power.charging
                   ? qsTr("Battery %1%, charging").arg(Services.power.batteryPercent)
                   : qsTr("Battery %1%").arg(Services.power.batteryPercent)
        }
    }

    Island {
        id: sleepIsland
        visible: Services.session.canSuspend
        width: height
        animateWidth: false
        padding: 0
        text: qsTr("Sleep")
        onClicked: { root.activity(); Services.session.suspend(); }

        Item {
            width: Theme.islandHeight
            height: Theme.islandHeight
            Icon {
                anchors.centerIn: parent
                name: "moon"
                size: 16
                color: Theme.text
            }
        }
        Tooltip {
            text: qsTr("Sleep")
            visible: sleepIsland.hovered || sleepIsland.visualFocus
        }
    }

    // Icon + short value inside an island, with a tooltip and a full name.
    component StatusItem: Row {
        id: si
        property string iconName
        property color iconColor: Theme.text
        property string text
        property string label: text
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        spacing: Theme.space4 + Theme.space2
        Accessible.role: Accessible.StaticText
        Accessible.name: label

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: si.iconName
            size: 16
            color: si.iconColor
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: si.text
            font: Theme.typeLabelTnum
            color: Theme.text
            Accessible.ignored: true
        }
        HoverHandler { id: siHover }
        Tooltip {
            text: si.label
            visible: siHover.hovered
        }
    }
}
