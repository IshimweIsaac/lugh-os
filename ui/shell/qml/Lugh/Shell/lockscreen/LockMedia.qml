// Lock screen, bottom left: the playing track and its controls, compact.
// Privacy: title and artist only, no artwork.
import QtQuick
import Lugh.UI
import Lugh.Shell

Island {
    id: root

    // Room the title may take (the host derives it from the screen width).
    property real maxTextWidth: 240

    // Any control used (the host restarts its idle countdown).
    signal activity()

    interactive: false
    animateWidth: false
    leftPadding: Theme.space12
    rightPadding: Theme.space2
    spacing: Theme.space2
    text: qsTr("Media")

    Icon {
        anchors.verticalCenter: parent.verticalCenter
        name: "music-2"
        size: 14
        color: Theme.textMuted
    }
    Item { width: Theme.space4; height: 1 }
    Text {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(implicitWidth, Math.max(80, Math.min(240, maxTextWidth * 0.2)))
        elide: Text.ElideRight
        text: Services.media.artist !== ""
              ? qsTr("%1 · %2").arg(Services.media.title).arg(Services.media.artist)
              : Services.media.title
        font: Theme.typeLabel
        color: Theme.text
        Accessible.role: Accessible.StaticText
        Accessible.name: qsTr("Now playing: %1").arg(text)
    }
    Item { width: Theme.space4; height: 1 }
    IconButton {
        anchors.verticalCenter: parent.verticalCenter
        iconName: "skip-back"; iconSize: 14
        tooltip: qsTr("Previous track")
        focusPolicy: Qt.TabFocus
        onClicked: { root.activity(); Services.media.previous(); }
    }
    IconButton {
        anchors.verticalCenter: parent.verticalCenter
        iconName: Services.media.playing ? "pause" : "play"; iconSize: 14
        tooltip: Services.media.playing ? qsTr("Pause") : qsTr("Play")
        focusPolicy: Qt.TabFocus
        onClicked: { root.activity(); Services.media.playPause(); }
    }
    IconButton {
        anchors.verticalCenter: parent.verticalCenter
        iconName: "skip-forward"; iconSize: 14
        tooltip: qsTr("Next track")
        focusPolicy: Qt.TabFocus
        onClicked: { root.activity(); Services.media.next(); }
    }
}
