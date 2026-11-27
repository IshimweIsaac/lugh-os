import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secToggles
    name: "toggles"
    title: "Toggle and SegmentedControl"
    caption: "On is an accent track with the knob right and a check in the knob, so state never relies on color. "
        + "Segments share one sliding pill that springs between options."

    GridLayout {
        columns: 6
        columnSpacing: Theme.space24
        rowSpacing: Theme.space8
        Cap { text: "Off" }
        Cap { text: "On" }
        Cap { text: "Pressed" }
        Cap { text: "Focus" }
        Cap { text: "Disabled off" }
        Cap { text: "Disabled on" }
        Toggle {}
        Toggle { checked: true }
        Toggle { checked: true; down: true }
        Toggle { checked: true; property string galleryRing: "indicator.children.0" }
        Toggle { enabled: false; disabledReason: "Managed by your organization" }
        Toggle { enabled: false; checked: true }
    }
    ColumnLayout {
        Layout.preferredWidth: 380
        spacing: Theme.space4
        Toggle { text: "Wi-Fi"; checked: true }
        Toggle { text: "Do not disturb" }
        Toggle { text: "Bluetooth"; enabled: false; disabledReason: "No Bluetooth adapter found" }
        Toggle { text: "Automatically install security updates and restart at night when idle"; checked: true }
    }
    Rule {}
    GridLayout {
        columns: 2
        columnSpacing: Theme.space16
        rowSpacing: Theme.space12
        RowLabel { text: "text" }
        SegmentedControl { implicitWidth: 300; model: ["Lugh", "Classic", "Focus"]; currentIndex: 0 }
        RowLabel { text: "icon + text" }
        SegmentedControl {
            implicitWidth: 220
            model: [{ text: "Grid", iconName: "layout-grid" }, { text: "List", iconName: "list" }]
            currentIndex: 1
        }
        RowLabel { text: "focus" }
        SegmentedControl {
            implicitWidth: 300
            model: ["Small", "Medium", "Large"]
            currentIndex: 1
            property string galleryRing: "background"
        }
        RowLabel { text: "disabled" }
        SegmentedControl { implicitWidth: 300; enabled: false; model: ["Lugh", "Classic", "Focus"]; currentIndex: 2 }
    }
}
