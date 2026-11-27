// Launcher with an empty query: one row of recent apps (the keyboard-current
// tile marked by a gliding pill) and the key hints.
import QtQuick
import Lugh.UI

Item {
    id: emptyView

    property var recent: null       // ListModel: appId, name, icon
    property int recentCount: 0
    property int recentIndex: -1
    property bool tileGlide: false  // the pill glides (keyboard moved it)
    property int inset: 6

    signal activateRecent(string appId)

    readonly property bool hasRecent: recentCount > 0
    implicitHeight: footer.y + footer.height

    component Hint: Row {
        property alias keys: rep.model
        property alias label: lbl.text
        spacing: Theme.space4
        Repeater {
            id: rep
            delegate: Keycap {
                required property string modelData
                text: modelData
            }
        }
        Text {
            id: lbl
            leftPadding: Theme.space2
            anchors.verticalCenter: parent.verticalCenter
            font: Theme.typeCaption
            color: Theme.textMuted
        }
    }

    Caption {
        id: recentHeader
        x: Theme.space16
        height: 24
        verticalAlignment: Text.AlignBottom
        bottomPadding: Theme.space2
        text: qsTr("Recent")
        visible: emptyView.hasRecent
    }

    Item {
        id: tiles
        readonly property int tileWidth: Math.floor((parent.width - 2 * x) / Math.max(5, emptyView.recentCount))
        x: emptyView.inset
        y: emptyView.hasRecent ? 24 + Theme.space4 : 0
        width: parent.width - 2 * x
        height: emptyView.hasRecent ? 78 : 0
        visible: emptyView.hasRecent
        Accessible.role: Accessible.List
        Accessible.name: qsTr("Recent apps")

        // Keyboard-current tile: the same pill, gliding sideways.
        Rectangle {
            visible: emptyView.recentIndex >= 0
            x: Math.max(0, emptyView.recentIndex) * tiles.tileWidth + 1
            width: tiles.tileWidth - 2
            height: parent.height
            radius: Theme.radiusLg
            color: Theme.selectedBg
            border.width: 1
            border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.45)
            Behavior on x { enabled: emptyView.tileGlide && !Theme.reduceMotion; Snappy {} }
        }

        Row {
            Repeater {
                model: emptyView.recent
                delegate: RecentTile {
                    visible: index < 6
                    width: tiles.tileWidth
                    height: tiles.height
                    current: index === emptyView.recentIndex
                    onClicked: idx => emptyView.activateRecent(emptyView.recent.get(idx).appId)
                }
            }
        }
    }

    // The keys, once.
    Item {
        id: footer
        y: tiles.y + tiles.height + (emptyView.hasRecent ? Theme.space8 : 0)
        width: parent.width
        height: 36

        Rectangle {
            visible: emptyView.hasRecent
            x: Theme.space16
            width: parent.width - 2 * x
            height: 1
            color: Theme.glassBorder
        }
        Row {
            x: Theme.space16
            anchors.verticalCenter: parent.verticalCenter
            spacing: Theme.space16

            Hint { keys: ["↑", "↓"]; label: qsTr("move") }
            Hint { keys: ["↵"]; label: qsTr("open") }
        }
        Hint {
            anchors.right: parent.right
            anchors.rightMargin: Theme.space16
            anchors.verticalCenter: parent.verticalCenter
            keys: ["esc"]; label: qsTr("close")
        }
    }
}
