// The liquid components in every state, on a plain background (liquid.qml, left half).
import QtQuick
import QtQuick.Layouts
import Lugh.UI

ColumnLayout {
    property alias focusToggle: focusToggle
    property alias focusChip: focusChip

    component Caption: Text {
        font: Theme.typeCaption
        color: Theme.textMuted
    }
    component SectionTitle: Text {
        font: Theme.typeTitle3
        color: Theme.text
    }

    spacing: Theme.space12

    Text { text: "LughUI · Liquid"; font: Theme.typeTitle1; color: Theme.text }
    Caption {
        text: (Theme.dark ? "Dark" : "Light") + " · " + Theme.accentName
              + (Theme.reduceMotion ? " · reduce motion" : "")
    }

    SectionTitle { text: "IconToggle" }
    Row {
        spacing: Theme.space16
        Column { spacing: 4; IconToggle { iconName: "bluetooth"; label: "Bluetooth" } Caption { text: "off" } }
        Column { spacing: 4; IconToggle { iconName: "wifi-off"; checkedIconName: "wifi"; label: "Wi-Fi"; checked: true } Caption { text: "on" } }
        Column { spacing: 4; IconToggle { iconName: "wifi-off"; checkedIconName: "wifi"; label: "Wi-Fi"; checked: true; hasDetail: true } Caption { text: "detail" } }
        Column { spacing: 4; IconToggle { iconName: "bluetooth"; label: "Bluetooth"; hasDetail: true } Caption { text: "off+detail" } }
        Column { spacing: 4; IconToggle { iconName: "wifi-off"; label: "Wi-Fi"; busy: true } Caption { text: "busy" } }
        Column { spacing: 4; IconToggle { iconName: "wifi"; label: "Wi-Fi"; checked: true; busy: true } Caption { text: "busy on" } }
        Column { spacing: 4; IconToggle { iconName: "moon"; label: "Night light"; down: true } Caption { text: "pressed" } }
        Column { spacing: 4; IconToggle { id: focusToggle; iconName: "moon"; label: "Night light"; checked: true } Caption { text: "focus" } }
        Column { spacing: 4; IconToggle { iconName: "plane"; label: "Airplane mode"; enabled: false } Caption { text: "disabled" } }
    }
    Row {
        spacing: Theme.space16
        IconToggle { iconName: "bell-off"; label: "Do not disturb"; checked: true; tone: "danger" }
        IconToggle { iconName: "zap"; label: "Power saver"; checked: true; tone: "success" }
        IconToggle { iconName: "monitor"; label: "Cast"; checked: true; tone: "info" }
        IconToggle { iconName: "keyboard"; label: "Keyboard"; checked: true; tone: "neutral" }
        IconToggle { iconName: "sun"; label: "Brightness"; size: 40; checked: true }
        IconToggle { iconName: "sun"; label: "Brightness"; size: 40; hasDetail: true }
        Caption { text: "tones · size 40"; anchors.verticalCenter: parent.verticalCenter }
    }

    SectionTitle { text: "Chip" }
    Row {
        spacing: Theme.space8
        Chip { text: "Speakers"; iconName: "speaker" }
        Chip { text: "Headphones"; iconName: "headphones"; selected: true }
        Chip { text: "Balanced" }
        Chip { text: "Performance"; selected: true }
        Chip { text: "Pressed"; down: true }
        Chip { id: focusChip; text: "HDMI"; iconName: "monitor" }
        Chip { text: "Disabled"; iconName: "usb"; enabled: false }
        Chip { text: "A very long output device name"; width: 130 }
    }

    SectionTitle { text: "Slider · compact" }
    RowLayout {
        spacing: Theme.space16
        Slider { compact: true; iconName: "volume-2"; value: 0.62; showValue: true; Layout.preferredWidth: 260 }
        Slider { compact: true; value: 0.3; Layout.preferredWidth: 140 }
        Slider { compact: true; iconName: "sun"; value: 0.8; enabled: false; Layout.preferredWidth: 140 }
    }
    Slider { iconName: "volume-2"; value: 0.4; showValue: true; Layout.preferredWidth: 300 }

    SectionTitle { text: "Drawer" }
    Rectangle {
        Layout.preferredWidth: 420
        implicitHeight: drawerCol.implicitHeight + 2 * Theme.space12
        radius: Theme.radiusMd
        color: Theme.surface
        border.width: 1
        border.color: Theme.border
        Column {
            id: drawerCol
            x: Theme.space12; y: Theme.space12
            width: parent.width - 2 * Theme.space12
            Text { text: "Expanded drawer ⌄"; font: Theme.typeLabel; color: Theme.text; height: 24 }
            Drawer {
                width: parent.width
                expanded: true
                Column {
                    width: parent.width
                    spacing: Theme.space8
                    Row { spacing: Theme.space8; Chip { text: "Speakers"; selected: true } Chip { text: "HDMI" } }
                    Slider { compact: true; iconName: "mic"; value: 0.5; width: parent.width }
                }
            }
            Text { text: "Collapsed drawer ›  (nothing below)"; font: Theme.typeLabel; color: Theme.text; height: 24 }
            Drawer {
                width: parent.width
                expanded: false
                Rectangle { width: parent.width; implicitHeight: 80; color: Theme.danger }
            }
            Caption { text: "end of card" }
        }
    }

    SectionTitle { text: "Squish" }
    Row {
        spacing: Theme.space24
        Repeater {
            model: [{ t: "rest", p: false, h: false }, { t: "hover (lift 2)", p: false, h: true }, { t: "pressed", p: true, h: false }]
            Column {
                required property var modelData
                spacing: 4
                Squish {
                    pressed: modelData.p; hovered: modelData.h; lift: 2
                    Rectangle {
                        width: 48; height: 48; radius: Theme.radiusMd; color: Theme.accent
                        Icon { anchors.centerIn: parent; name: "app-window"; size: 22; color: Theme.onAccent }
                    }
                }
                Caption { text: modelData.t }
            }
        }
    }
}
