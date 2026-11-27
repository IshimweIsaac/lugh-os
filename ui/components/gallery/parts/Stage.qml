// A quiet stage for floating things (popups, shadows): bg with a hairline.
import QtQuick
import Lugh.UI

Rectangle {
    color: Theme.bg
    radius: Theme.radiusMd
    border.width: 1
    border.color: Theme.border
}
