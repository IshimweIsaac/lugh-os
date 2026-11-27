// Control center › notifications: count, Do Not Disturb, clear, the newest
// three (tap to expand; `cc.openNid`), "Show all" → notification center.
// The auto-fit may show fewer (`cc.notificationLimit`); an expanded card
// always stays. Rebuilt on history change, only while the panel is shown.
import QtQuick
import Lugh.UI
import Lugh.Shell
import "../notifications" as Notif

Column {
    id: section

    property var cc
    property int _rev: 0
    property double now: Date.now()
    readonly property var recent: {
        _rev;
        const h = Services.notifications.history, out = [];
        if (!cc.shown || !ShellSettings.quickShowNotifications) return out;
        for (let i = 0; i < Math.min(cc.maxNotifications, h.count); ++i) {
            const r = h.get(i);
            out.push({ nid: r.nid, appName: r.appName, appIcon: r.appIcon, summary: r.summary, body: r.body,
                       urgency: r.urgency, time: r.time, actions: r.actions, image: r.image });
        }
        return out;
    }
    // Cards shown: the auto-fit's limit, plus an expanded one.
    readonly property int shownCount: {
        let n = Math.min(recent.length, cc.notificationLimit);
        for (let i = n; i < recent.length; ++i)
            if (recent[i].nid === cc.openNid) n = i + 1;
        return n;
    }

    // Resting height with at most `limit` cards.
    function heightFor(limit) {
        const count = Services.notifications.count;
        const k = Math.min(Math.min(count, cc.maxNotifications), limit);
        return header.height + k * (spacing + cc.cardHeight)
             + (count === 0 ? spacing + emptyRow.height : 0)
             + (count > k ? spacing + showAll.height : 0);
    }
    function refresh() { now = Date.now(); _rev++; }
    function _toggle(nid) { cc.openNid = cc.openNid === nid ? -1 : nid; }

    spacing: Theme.space4

    Connections {
        target: Services.notifications.history
        enabled: section.cc.shown
        function onCountChanged() { section._rev++; }
        function onDataChanged() { section._rev++; }
    }
    Timer {     // relative times, only while open
        interval: 30000
        repeat: true
        running: section.cc.open
        onTriggered: section.now = Date.now()
    }

    Item {
        id: header
        width: parent.width
        height: 28

        Text {
            id: heading
            x: Theme.space4
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Notifications")
            font: Theme.typeCaption
            color: Theme.textMuted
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
        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: Theme.space2

            Button {
                anchors.verticalCenter: parent.verticalCenter
                visible: Services.notifications.count > 0
                text: qsTr("Clear all")
                size: "sm"
                variant: "ghost"
                Accessible.name: qsTr("Clear all notifications")
                onClicked: Services.notifications.clearAll()
            }
            IconButton {
                anchors.verticalCenter: parent.verticalCenter
                size: 28; iconSize: 14
                iconName: Services.notifications.dnd ? "bell-off" : "bell"
                tooltip: Services.notifications.dnd ? qsTr("Turn off Do Not Disturb") : qsTr("Do Not Disturb")
                checkable: true
                checked: Services.notifications.dnd
                onClicked: {
                    Services.notifications.setDnd(!Services.notifications.dnd);
                    checked = Qt.binding(() => Services.notifications.dnd);
                }
            }
        }
    }

    Repeater {
        model: section.recent
        Item {
            id: slot
            required property var modelData
            required property int index
            visible: index < section.shownCount
            width: parent.width
            height: card.height

            HoverHandler { id: cardHover }
            Notif.NotificationCard {
                id: card
                width: parent.width
                height: implicitHeight
                fill: section.cc.cardFill
                showIcon: true
                collapsedHeight: section.cc.cardHeight
                padding: Theme.space12
                bodyLines: 3
                includeDefault: true
                nid: slot.modelData.nid
                appName: slot.modelData.appName
                appIcon: slot.modelData.appIcon
                summary: slot.modelData.summary
                body: slot.modelData.body
                urgency: slot.modelData.urgency
                time: slot.modelData.time
                actions: slot.modelData.actions
                image: slot.modelData.image
                now: section.now
                expanded: section.cc.openNid === slot.modelData.nid
                closeVisible: cardHover.hovered || card.activeFocus
                hovered: cardHover.hovered
                pressed: cardTap.pressed
                onCloseRequested: Services.notifications.dismiss(slot.modelData.nid)
                Accessible.onPressAction: section._toggle(slot.modelData.nid)

                TapHandler {
                    id: cardTap
                    onTapped: section._toggle(slot.modelData.nid)
                }
            }
        }
    }

    Item {
        id: emptyRow
        visible: Services.notifications.count === 0
        width: parent.width
        height: 36
        Row {
            anchors.centerIn: parent
            spacing: Theme.space8
            Icon { name: "bell"; size: 14; color: Theme.textMuted; anchors.verticalCenter: parent.verticalCenter }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("No notifications")
                font: Theme.typeCaption
                color: Theme.textMuted
            }
        }
    }

    Button {
        id: showAll
        visible: Services.notifications.count > section.shownCount
        anchors.horizontalCenter: parent.horizontalCenter
        size: "sm"
        variant: "ghost"
        text: qsTr("Show all %1").arg(Services.notifications.count)
        Accessible.name: qsTr("Show all %1 notifications").arg(Services.notifications.count)
        onClicked: ShellState.toggleNotificationCenter()
    }
}
