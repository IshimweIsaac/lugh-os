import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secChips
    name: "chips"
    title: "Chip"
    caption: "Small selectable capsules for audio outputs and power profiles: 28 px in a 32 px hit target. "
        + "Selected = accent tint, accent text and a check that replaces the icon."

    Flow {
        Layout.fillWidth: true
        spacing: Theme.space16
        Spec { cap: "rest"; Chip { text: "Speakers"; iconName: "speaker" } }
        Spec { cap: "selected"; Chip { text: "Headphones"; iconName: "headphones"; selected: true } }
        Spec { cap: "no icon"; Chip { text: "Balanced" } }
        Spec { cap: "selected, no icon"; Chip { text: "Performance"; selected: true } }
        Spec { cap: "pressed"; Chip { text: "HDMI"; iconName: "monitor"; down: true } }
        Spec { cap: "focus"; Chip { text: "USB audio"; iconName: "usb"; property string galleryRing: "background" } }
        Spec { cap: "focus selected"; Chip { text: "Speakers"; selected: true; property string galleryRing: "background" } }
        Spec { cap: "disabled"; Chip { text: "Bluetooth"; iconName: "bluetooth"; enabled: false } }
        Spec { cap: "disabled selected"; Chip { text: "Bluetooth"; selected: true; enabled: false } }
        Spec { cap: "elided · 130"; Chip { text: "LG UltraFine Display Audio"; iconName: "monitor"; width: 130 } }
    }
    Rule {}
    Sub { text: "On glass · single choice" }
    Backdrop {
        id: chipStage
        property string profile: "balanced"
        Layout.fillWidth: true
        implicitHeight: chipGlass.height + 2 * Theme.space24
        GlassPanel {
            id: chipGlass
            anchors.centerIn: parent
            width: chipRow.implicitWidth + 2 * Theme.space12
            height: chipRow.implicitHeight + 2 * Theme.space12
            Row {
                id: chipRow
                x: Theme.space12; y: Theme.space12
                spacing: Theme.space8
                Repeater {
                    model: [["saver", "Power saver", "leaf"], ["balanced", "Balanced", "gauge"], ["perf", "Performance", "rocket"]]
                    Chip {
                        required property var modelData
                        text: modelData[1]; iconName: modelData[2]
                        selected: chipStage.profile === modelData[0]
                        onClicked: chipStage.profile = modelData[0]
                    }
                }
            }
        }
    }
}
