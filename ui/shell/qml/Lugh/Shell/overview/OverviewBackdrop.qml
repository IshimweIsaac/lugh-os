// The overview's dimmed backdrop. The compositor blurs behind the layer
// (layer rule for `lugh-overview`); in previews Theme.backdrop (the
// pre-blurred wallpaper) is drawn under the tint instead.
import QtQuick
import Lugh.UI

Item {
    visible: opacity > 0

    ShaderEffectSource {
        anchors.fill: parent
        visible: Theme.backdrop !== null && Theme.transparency
        sourceItem: visible ? Theme.backdrop : null
        hideSource: false
        live: false
    }
    Rectangle {
        anchors.fill: parent
        color: !Theme.transparency ? Theme.bg
             : Theme.dark ? Qt.rgba(20 / 255, 19 / 255, 17 / 255, 0.64)
             : Qt.rgba(247 / 255, 246 / 255, 243 / 255, 0.58)
    }
}
