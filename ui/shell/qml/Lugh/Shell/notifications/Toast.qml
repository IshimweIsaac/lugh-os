// One notification toast in NotificationPopups' stack: drops in on the
// liquid spring, expires after stack.timeoutMs (held while stack.paused),
// expands on hover / focus / critical, swipes right into the center.
import QtQuick
import Lugh.UI
import Lugh.Shell
import "notify.js" as N

Item {
    id: toast

    property Item stack     // the NotificationPopups root

    required property int index
    required property int nid
    required property string appName
    required property string appIcon
    required property string summary
    required property string body
    required property int urgency
    required property double time
    required property string actions
    required property string image

    readonly property bool inStack: index >= 0 && index < stack.maxVisible
    readonly property bool critical: urgency === 2
    readonly property bool hasDefault: N.hasDefaultAction(actions)
    readonly property real restHeight: card.targetHeight

    width: ListView.view ? ListView.view.width : stack.toastWidth
    height: inStack ? card.height + stack.gap : 0
    z: -index
    onRestHeightChanged: stack._relayout()

    // Enter: drop in from the top-right. Done here, not as a ListView
    // `add` transition: ListView ignores height changes of delegates
    // in an add transition, which left toasts overlapping.
    ParallelAnimation {
        id: enter
        Liquid { target: slot; property: "x"; from: 28; to: 0 }
        Liquid { target: slot; property: "y"; from: -22; to: 0 }
        Liquid { target: slot; property: "scale"; from: 0.9; to: 1; epsilon: 0.001 }
        Fade { target: slot; property: "opacity"; from: 0; to: 1 }
    }
    Fade { id: enterFade; target: slot; property: "opacity"; from: 0; to: 1 }

    Component.onCompleted: {
        if (Theme.reduceMotion) enterFade.start(); else enter.start();
        stack._relayout();
        if (index === 0) stack._announce((critical ? qsTr("Urgent notification from %1: %2") : qsTr("Notification from %1: %2"))
                       .arg(appName).arg(summary !== "" ? summary : N.plain(body)));
    }

    Timer {
        interval: stack.timeoutMs
        running: toast.inStack && !toast.critical && !stack.paused && !swipe.active
        onTriggered: Services.notifications.expire(toast.nid)
    }

    HoverHandler { id: toastHover }

    // Moved by the enter animation; the card inside moves on swipe.
    Item {
        id: slot
        width: parent.width
        height: card.height
        opacity: 0
        transformOrigin: Item.TopRight

        NotificationCard {
            id: card
            width: parent.width
            height: implicitHeight
            glass: true
            collapsedHeight: stack.collapsedHeight
            nid: toast.nid
            appName: toast.appName
            appIcon: toast.appIcon
            summary: toast.summary
            body: toast.body
            urgency: toast.urgency
            time: toast.time
            actions: toast.actions
            image: toast.image
            now: stack._now
            expanded: toast.critical || toastHover.hovered || activeFocus || swipe.active
                      || (stack.forceExpanded && toast.index === 0)
            closeVisible: expanded
            hovered: toast.hasDefault && toastHover.hovered
            pressed: tap.pressed
            onCloseRequested: Services.notifications.dismiss(toast.nid)

            Accessible.role: Accessible.AlertMessage

            // Beyond the 3rd: fade out in place (it is at the bottom).
            opacity: (toast.inStack ? 1 : 0) * Math.max(0, 1 - Math.max(0, x) / 200)
            visible: opacity > 0
            Behavior on opacity {
                enabled: !swipe.active
                Fade {}
            }

            // Swipe right to send it to the notification center.
            DragHandler {
                id: swipe
                target: card
                yAxis.enabled: false
                xAxis.minimum: 0
                xAxis.maximum: stack.toastWidth
                onActiveChanged: {
                    if (active) return;
                    if (card.x > 96) swipeOut.start();
                    else if (Theme.reduceMotion) card.x = 0;
                    else settle.start();
                }
            }
            Liquid { id: settle; target: card; property: "x"; to: 0 }
            SequentialAnimation {
                id: swipeOut
                Fade { target: card; property: "x"; to: stack.toastWidth * 0.75 }
                ScriptAction { script: Services.notifications.expire(toast.nid) }
            }
            TapHandler {
                id: tap
                enabled: toast.hasDefault
                cursorShape: Qt.PointingHandCursor
                onTapped: Services.notifications.invokeAction(toast.nid, "default")
            }
        }
    }
}
