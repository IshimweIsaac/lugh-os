// The big clock and the date under it: the hero of the lock screen and the
// greeter. The host supplies the strings and the clock's pixel size.
//
//   ClockHero { time: Services.clock.time; date: Services.clock.longDate; pixelSize: 140 }
import QtQuick

Column {
    id: root

    property string time
    property string date
    property int pixelSize: 140

    spacing: Theme.space4

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        text: root.time
        font.family: Theme.fontUi
        font.pixelSize: root.pixelSize
        font.weight: 250
        font.features: { "tnum": 1 }
        font.letterSpacing: -root.pixelSize * 0.03
        color: Theme.text
        Accessible.role: Accessible.StaticText
        Accessible.name: qsTr("Time %1").arg(text)
    }
    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        text: root.date
        font.family: Theme.fontUi
        font.pixelSize: Math.round(root.pixelSize * 0.16)
        font.weight: 500
        color: Theme.text
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }
}
