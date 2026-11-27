// A warm, busy backdrop (shapes and text) to judge glass against.
import QtQuick
import Lugh.UI

Item {
    id: backdrop
    clip: true

    Rectangle { anchors.fill: parent; color: Theme.warningFill; opacity: 0.55 }
    Repeater {
        model: 14
        Rectangle {
            required property int index
            x: (index * 137) % (backdrop.width - 60) - 40
            y: (index * 211) % (backdrop.height - 60) - 40
            width: 120 + (index * 53) % 180
            height: width * (0.5 + (index % 3) * 0.3)
            radius: index % 2 ? width / 2 : Theme.radiusLg
            rotation: index * 23
            color: [Theme.accent, Theme.danger, Theme.text, Theme.info, Theme.surface][index % 5]
            opacity: 0.75
        }
    }
    Repeater {
        model: 9
        Text {
            required property int index
            x: 30 + (index * 173) % (backdrop.width - 220)
            y: 40 + index * 96
            text: "Umuhanzi w'Ijuru · Kigali Heights"
            font: Theme.typeTitle2
            color: index % 2 ? Theme.bg : Theme.text
        }
    }
}
