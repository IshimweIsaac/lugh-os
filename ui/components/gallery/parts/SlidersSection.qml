import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secSliders
    name: "sliders"
    title: "Slider"
    caption: "The thick control-center slider. The leading icon is a button (mute, night light) and turns "
        + "onAccent exactly where the fill covers it."

    GridLayout {
        columns: 2
        columnSpacing: Theme.space16
        rowSpacing: Theme.space12
        RowLabel { text: "plain" }
        Slider { Layout.fillWidth: true; value: 0.35 }
        RowLabel { text: "icon + value" }
        Slider { Layout.fillWidth: true; iconName: "volume-2"; iconTooltip: "Mute"; showValue: true; value: 0.62 }
        RowLabel { text: "pressed" }
        Slider { Layout.fillWidth: true; iconName: "sun"; iconTooltip: "Night light"; showValue: true; value: 0.8; pressed: true }
        RowLabel { text: "focus" }
        Slider { Layout.fillWidth: true; iconName: "volume-2"; showValue: true; value: 0.45; property string galleryRing: "background" }
        RowLabel { text: "disabled" }
        Slider { Layout.fillWidth: true; iconName: "mic"; showValue: true; value: 0.5; enabled: false }
        RowLabel { text: "empty (0%)" }
        Slider { Layout.fillWidth: true; iconName: "volume-x"; iconTooltip: "Unmute"; showValue: true; value: 0 }
        RowLabel { text: "full (100%)" }
        Slider { Layout.fillWidth: true; iconName: "sun"; showValue: true; value: 1 }
        RowLabel { text: "narrow 160" }
        Slider { Layout.preferredWidth: 160; iconName: "volume-1"; showValue: true; value: 0.08 }
    }
    Rule {}
    Sub { text: "Compact · 20 px track" }
    Note { text: "`compact: true` for islands, the OSD and control-center rows. Same API, 14 px icon, 32 px hit target." }
    GridLayout {
        columns: 2
        columnSpacing: Theme.space16
        rowSpacing: Theme.space8
        RowLabel { text: "plain" }
        Slider { Layout.fillWidth: true; compact: true; value: 0.35 }
        RowLabel { text: "icon + value" }
        Slider { Layout.fillWidth: true; compact: true; iconName: "volume-2"; iconTooltip: "Mute"; showValue: true; value: 0.62 }
        RowLabel { text: "pressed" }
        Slider { Layout.fillWidth: true; compact: true; iconName: "sun"; showValue: true; value: 0.8; pressed: true }
        RowLabel { text: "focus" }
        Slider { Layout.fillWidth: true; compact: true; iconName: "mic"; showValue: true; value: 0.45; property string galleryRing: "background" }
        RowLabel { text: "disabled" }
        Slider { Layout.fillWidth: true; compact: true; iconName: "mic"; showValue: true; value: 0.5; enabled: false }
        RowLabel { text: "empty · full" }
        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.space16
            Slider { Layout.fillWidth: true; compact: true; iconName: "volume-x"; value: 0 }
            Slider { Layout.fillWidth: true; compact: true; iconName: "sun"; value: 1 }
        }
        RowLabel { text: "narrow 140" }
        Slider { Layout.preferredWidth: 140; compact: true; iconName: "volume-1"; value: 0.08 }
    }
}
