// The overview's keyboard hints: a row of key caps with captions.
import QtQuick
import Lugh.UI

Row {
    spacing: Theme.space24

    Repeater {
        model: [
            { k: "← ↑ ↓ →", t: qsTr("Choose") },
            { k: "Enter", t: qsTr("Switch") },
            { k: qsTr("Drag"), t: qsTr("Move a window") },
            { k: "Esc", t: qsTr("Close") },
        ]
        delegate: Row {
            required property var modelData
            spacing: Theme.space8
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: keyText.implicitWidth + 2 * Theme.space8
                height: 20
                radius: Theme.radiusSm
                color: Theme.dark ? Qt.rgba(1, 1, 1, 0.08) : Qt.rgba(0, 0, 0, 0.06)
                border.width: 1
                border.color: Theme.glassBorder
                Text {
                    id: keyText
                    anchors.centerIn: parent
                    text: modelData.k
                    font: Theme.typeCaptionTnum
                    color: Theme.text
                }
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.t
                font: Theme.typeCaption
                color: Theme.textMuted
            }
        }
    }
}
