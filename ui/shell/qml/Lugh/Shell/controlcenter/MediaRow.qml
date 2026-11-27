// Control center › one slim now-playing row: cover, title/artist, transport.
import QtQuick
import Lugh.UI
import Lugh.Shell

Rectangle {
    id: row

    readonly property var media: Services.media

    height: 44
    radius: Theme.radiusLg
    border.width: 1
    border.color: Theme.glassBorder

    Rectangle {
        id: art
        x: 6
        anchors.verticalCenter: parent.verticalCenter
        width: 32
        height: 32
        radius: Theme.radiusMd
        color: Theme.selectedBg
        clip: true
        Icon {
            anchors.centerIn: parent
            name: "music"
            size: 16
            color: Theme.accentText
            visible: cover.status !== Image.Ready
        }
        Image {
            id: cover
            anchors.fill: parent
            source: row.media.artUrl
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            visible: status === Image.Ready
        }
    }
    Column {
        anchors.left: art.right
        anchors.leftMargin: 10
        anchors.right: transport.left
        anchors.rightMargin: Theme.space4
        anchors.verticalCenter: parent.verticalCenter
        Accessible.role: Accessible.StaticText
        Accessible.name: qsTr("Now playing: %1").arg(nowTitle.text + (nowArtist.text !== "" ? ", " + nowArtist.text : ""))

        Text {
            id: nowTitle
            width: parent.width
            text: row.media.title !== "" ? row.media.title : row.media.player
            font: Theme.typeLabel
            color: Theme.text
            elide: Text.ElideRight
            maximumLineCount: 1
        }
        Text {
            id: nowArtist
            width: parent.width
            visible: text !== ""
            text: row.media.artist
            font: Theme.typeCaption
            color: Theme.textMuted
            elide: Text.ElideRight
            maximumLineCount: 1
        }
    }
    Row {
        id: transport
        anchors.right: parent.right
        anchors.rightMargin: Theme.space4
        anchors.verticalCenter: parent.verticalCenter

        IconButton {
            size: 28; iconSize: 14
            iconName: "skip-back"
            tooltip: qsTr("Previous")
            onClicked: row.media.previous()
        }
        IconButton {
            size: 28; iconSize: 16
            iconName: row.media.playing ? "pause" : "play"
            tooltip: row.media.playing ? qsTr("Pause") : qsTr("Play")
            onClicked: row.media.playPause()
        }
        IconButton {
            size: 28; iconSize: 14
            iconName: "skip-forward"
            tooltip: qsTr("Next")
            onClicked: row.media.next()
        }
    }
}
