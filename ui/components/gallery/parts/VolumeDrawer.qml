// A slider row whose chevron opens a drawer in place: chips, per-app
// sliders, microphone.
import QtQuick
import QtQuick.Layouts
import Lugh.UI

Column {
    id: vd
    property bool expanded: false
    property string output: "spk"
    spacing: Theme.space8

    RowLayout {
        width: parent.width
        spacing: Theme.space4
        Slider { Layout.fillWidth: true; compact: true; iconName: "volume-2"; iconTooltip: "Mute"; value: 0.64 }
        IconButton {
            iconName: "chevron-down"
            tooltip: vd.expanded ? "Hide outputs" : "Show outputs"
            size: 28; iconSize: 16
            rotation: vd.expanded ? 180 : 0
            Behavior on rotation {
                enabled: !Theme.reduceMotion
                NumberAnimation { duration: Theme.durSmall; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easeStandard }
            }
            onClicked: vd.expanded = !vd.expanded
        }
    }
    Drawer {
        width: parent.width
        expanded: vd.expanded
        Column {
            width: parent.width
            spacing: Theme.space8
            Flow {
                width: parent.width
                spacing: Theme.space4
                Chip { text: "Speakers"; iconName: "speaker"; selected: vd.output === "spk"; onClicked: vd.output = "spk" }
                Chip { text: "Headphones"; iconName: "headphones"; selected: vd.output === "hp"; onClicked: vd.output = "hp" }
                Chip { text: "HDMI"; selected: vd.output === "hdmi"; onClicked: vd.output = "hdmi" }
            }
            Repeater {
                model: [["globe", "Firefox", 0.8], ["music", "VLC", 0.45]]
                RowLayout {
                    required property var modelData
                    width: parent.width
                    spacing: Theme.space8
                    Text {
                        Layout.preferredWidth: 52
                        text: modelData[1]; font: Theme.typeCaption; color: Theme.textMuted; elide: Text.ElideRight
                    }
                    Slider { Layout.fillWidth: true; compact: true; iconName: modelData[0]; value: modelData[2] }
                }
            }
            Slider { width: parent.width; compact: true; iconName: "mic"; iconTooltip: "Mute microphone"; value: 0.5 }
        }
    }
}
