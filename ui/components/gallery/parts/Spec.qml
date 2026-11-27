// A specimen with its state caption underneath.
import QtQuick
import Lugh.UI

Column {
    id: spec
    property string cap
    property color capColor: Theme.textMuted
    default property alias specimen: specHolder.data
    spacing: 6
    Item {
        id: specHolder
        width: childrenRect.width
        height: childrenRect.height
    }
    Text { text: spec.cap; font: Theme.typeCaption; color: spec.capColor }
}
