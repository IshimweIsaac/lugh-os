// Greeter, bottom left: the Lugh lockup and this computer's name.
import QtQuick
import Lugh.UI

Island {
    id: root

    property string hostName
    // Directory of the Lugh logo files (repo or install path).
    property string logoDir
    property real maxTextWidth: 240

    interactive: false
    animateWidth: false
    text: hostName

    Image {
        anchors.verticalCenter: parent.verticalCenter
        source: root.logoDir + (Theme.dark ? "lugh-lockup-dark.svg" : "lugh-lockup.svg")
        height: 16
        width: Math.round(height * 378.18 / 136)
        sourceSize: Qt.size(Math.ceil(width * Screen.devicePixelRatio), Math.ceil(height * Screen.devicePixelRatio))
        smooth: true
        Accessible.role: Accessible.Graphic
        Accessible.name: "Lugh"
    }
    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        visible: hostText.visible
        width: 1; height: 14
        color: Theme.glassBorder
    }
    Text {
        id: hostText
        anchors.verticalCenter: parent.verticalCenter
        visible: text !== ""
        width: Math.min(implicitWidth, root.maxTextWidth)
        elide: Text.ElideRight
        text: root.hostName
        font: Theme.typeLabel
        color: Theme.textMuted
        Accessible.role: Accessible.StaticText
        Accessible.name: qsTr("Computer name: %1").arg(text)
    }
}
