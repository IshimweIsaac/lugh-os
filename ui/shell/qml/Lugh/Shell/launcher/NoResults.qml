// Launcher message when a query finds nothing.
import QtQuick
import Lugh.UI

Column {
    id: noResults

    property string query: ""

    topPadding: Theme.space20
    bottomPadding: Theme.space20
    spacing: Theme.space2
    Accessible.role: Accessible.StaticText
    Accessible.name: noTitle.text + ". " + noBody.text

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        width: 32
        height: 32
        radius: 16
        color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.07)
        Icon {
            anchors.centerIn: parent
            name: "search-x"
            size: 16
            color: Theme.textMuted
        }
    }
    Item { width: 1; height: Theme.space8 }
    Text {
        id: noTitle
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(implicitWidth, parent.width - 2 * Theme.space32)
        horizontalAlignment: Text.AlignHCenter
        text: qsTr("No results for “%1”").arg(noResults.query)
        font: Theme.typeBodyStrong
        color: Theme.text
        elide: Text.ElideMiddle
    }
    Text {
        id: noBody
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(implicitWidth, parent.width - 2 * Theme.space32)
        horizontalAlignment: Text.AlignHCenter
        text: qsTr("Check the spelling, or try an app’s generic name, like “browser”.")
        font: Theme.typeCaption
        color: Theme.textMuted
        wrapMode: Text.Wrap
    }
}
