import QtQuick
import Lugh.UI

Rectangle {
    id: pc
    property color fg
    property color bgc
    property string label
    property real need: 4.5
    readonly property real ratio: GalleryState.contrast(fg, bgc)
    readonly property bool pass: ratio >= need
    implicitWidth: 150
    implicitHeight: 64
    radius: Theme.radiusSm
    color: bgc
    border.width: 1
    border.color: Theme.border
    Text {
        x: Theme.space12; y: Theme.space8
        text: "Aa"
        font: Theme.typeTitle3
        color: pc.fg
    }
    Text {
        x: Theme.space12; y: 36
        width: parent.width - 2 * Theme.space12
        text: pc.label
        font: Theme.typeCaption
        color: pc.fg
        elide: Text.ElideRight
    }
    Rectangle {
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: Theme.space8
        implicitWidth: verdict.implicitWidth + 12
        implicitHeight: 20
        radius: 10
        color: Theme.surface
        border.width: 1
        border.color: pc.pass ? Theme.border : Theme.danger
        Row {
            id: verdict
            anchors.centerIn: parent
            spacing: 3
            Icon {
                name: pc.pass ? "check" : "x"
                size: 12
                color: pc.pass ? Theme.success : Theme.danger
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                text: pc.ratio.toFixed(1)
                font: Theme.typeCaptionTnum
                color: Theme.text
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }
}
