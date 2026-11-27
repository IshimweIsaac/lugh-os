// The blurred default wallpaper, as the compositor would show it behind glass.
import QtQuick
import Lugh.UI

Rectangle {
    color: Theme.bg
    radius: Theme.radiusMd
    clip: true
    border.width: 1
    border.color: Theme.border
    Image {
        anchors.fill: parent
        anchors.margins: 1
        source: Qt.resolvedUrl("../../../../branding/wallpapers/dawn-" + (Theme.dark ? "dark" : "light") + "-blur.jpg")
        fillMode: Image.PreserveAspectCrop
        sourceSize.width: 960
        asynchronous: false
    }
}
