// Greeter user row: avatars in a row, the selected one larger and centered;
// a switch glides (Left/Right, Home/End, click).
import QtQuick
import Lugh.UI

FocusScope {
    id: picker

    property var users: []
    property int currentIndex: 0
    // Springs armed (off for the first layout).
    property bool ready: false

    // Asks the host to select user i (it may refuse while busy).
    signal selectRequested(int index)
    // Enter / Space or a click: on to the password.
    signal done()

    height: big
    activeFocusOnTab: users.length > 1
    Accessible.role: Accessible.List
    Accessible.name: qsTr("Users")

    readonly property int big: 88
    readonly property int small: 48
    readonly property int gap: Theme.space16
    property int _moving: 0
    readonly property bool gliding: _moving > 0

    Keys.onLeftPressed: picker.selectRequested(picker.currentIndex - 1)
    Keys.onRightPressed: picker.selectRequested(picker.currentIndex + 1)
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Home) { picker.selectRequested(0); event.accepted = true; }
        else if (event.key === Qt.Key_End) { picker.selectRequested(picker.users.length - 1); event.accepted = true; }
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
            picker.done(); event.accepted = true;
        }
    }

    // Zero-width anchor at the middle of the row: a resize moves
    // the avatars with it instead of making them glide.
    Item {
        id: rowCenter
        x: Math.round(picker.width / 2)
        Repeater {
            model: picker.users
            delegate: Item {
                id: userItem
                required property var modelData
                required property int index
                readonly property int rel: index - picker.currentIndex
                readonly property bool selected: rel === 0
                // Center of this avatar, from the middle of the row.
                readonly property real offset: rel === 0 ? 0
                    : Math.sign(rel) * ((picker.big + picker.small) / 2 + picker.gap
                                        + (Math.abs(rel) - 1) * (picker.small + picker.gap))

                width: picker.big
                height: picker.big
                x: Math.round(offset - width / 2)
                scale: selected ? 1 : picker.small / picker.big
                opacity: selected || hover.hovered ? 1 : 0.7
                visible: rowCenter.x + x + width > 0 && rowCenter.x + x < picker.width

                Behavior on x {
                    enabled: picker.ready && !Theme.reduceMotion
                    SpringAnimation {
                        spring: Theme.liquidSpring; damping: Theme.liquidDamping
                        mass: Theme.liquidMass; epsilon: Theme.springEpsilon
                        onRunningChanged: picker._moving += running ? 1 : -1
                    }
                }
                Behavior on scale {
                    enabled: picker.ready && !Theme.reduceMotion
                    SpringAnimation {
                        spring: Theme.liquidSpring; damping: Theme.liquidDamping
                        mass: Theme.liquidMass; epsilon: 0.0005
                    }
                }
                Behavior on opacity { NumberAnimation { duration: Theme.dur(Theme.durMicro) } }

                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.realName
                Accessible.checkable: true
                Accessible.checked: selected

                Avatar {
                    id: av
                    anchors.fill: parent
                    size: picker.big
                    source: userItem.modelData.avatar
                    name: userItem.modelData.realName
                }
                // Keyboard focus ring on the selected user.
                Rectangle {
                    anchors.centerIn: parent
                    width: parent.width + 2 * (Theme.focusRingOffset + Theme.focusRingWidth) + 4
                    height: width
                    radius: width / 2
                    color: "transparent"
                    border.width: Theme.focusRingWidth
                    border.color: Theme.focusRing
                    visible: userItem.selected && picker.activeFocus
                }
                HoverHandler { id: hover; cursorShape: userItem.selected ? Qt.ArrowCursor : Qt.PointingHandCursor }
                TapHandler {
                    onTapped: { picker.selectRequested(userItem.index); picker.done(); }
                }
                Tooltip {
                    text: userItem.modelData.realName
                    visible: hover.hovered && !userItem.selected
                }
            }
        }
    }
}
