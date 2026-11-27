// The control center's 2 × 4 toggle grid with its caption line (lugh-mode §3).
import QtQuick
import QtQuick.Layouts
import Lugh.UI

Column {
    id: cc
    property string captionText: "Wi-Fi · Kigali Heights 5G"
    property bool forceFocus: true
    spacing: Theme.space12

    Grid {
        columns: 4
        columnSpacing: Math.max(Theme.space8, (cc.width - 4 * 48) / 3)
        rowSpacing: Theme.space12
        Repeater {
            model: [
                { i: "wifi-off", c: "wifi", l: "Wi-Fi", s: "Kigali Heights 5G", on: true, d: true },
                { i: "bluetooth", l: "Bluetooth", s: "2 devices", d: true },
                { i: "moon", l: "Night light", s: "until 07:00", on: true },
                { i: "plane", l: "Airplane mode" },
                { i: "bell", c: "bell-off", l: "Do not disturb", f: true },
                { i: "sun-moon", l: "Dark style", on: true },
                { i: "zap", l: "Power profile", s: "Balanced", d: true, b: true },
                { i: "radio-tower", l: "Hotspot", x: true }
            ]
            IconToggle {
                required property var modelData
                property string galleryRing: cc.forceFocus && modelData.f ? GalleryState.ringIconToggle : ""
                iconName: modelData.i
                checkedIconName: modelData.c || ""
                label: modelData.l
                stateText: modelData.s || ""
                checked: !!modelData.on
                hasDetail: !!modelData.d
                busy: !!modelData.b
                enabled: !modelData.x
                onToggled: cc.captionText = label + " · " + (checked ? (stateText || "On") : "Off")
                onDetailRequested: cc.captionText = label + " · details"
            }
        }
    }
    RowLayout {
        width: parent.width
        spacing: Theme.space4
        Text {
            Layout.fillWidth: true
            text: cc.captionText
            font: Theme.typeCaption
            color: Theme.textMuted
            elide: Text.ElideRight
        }
        Icon { name: "chevron-right"; size: 14; color: Theme.textMuted }
    }
}
