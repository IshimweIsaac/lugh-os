import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secIconToggles
    name: "icontoggles"
    title: "IconToggle"
    caption: "Round 48 px toggles for the control center. On = tone fill growing from the center, and the icon "
        + "swaps so state is never color alone. The grid never spells the state: the caption line, tooltip and "
        + "accessible name do. A chevron tick marks toggles with a drawer (tick, long press, right click or →)."

    Flow {
        Layout.fillWidth: true
        spacing: Theme.space20
        Spec { cap: "off"; IconToggle { iconName: "bluetooth"; label: "Bluetooth" } }
        Spec { cap: "on"; IconToggle { iconName: "wifi-off"; checkedIconName: "wifi"; label: "Wi-Fi"; checked: true } }
        Spec { cap: "detail"; IconToggle { iconName: "bluetooth"; label: "Bluetooth"; hasDetail: true } }
        Spec { cap: "on + detail"; IconToggle { iconName: "wifi-off"; checkedIconName: "wifi"; label: "Wi-Fi"; checked: true; hasDetail: true } }
        Spec { cap: "busy"; IconToggle { iconName: "wifi-off"; label: "Wi-Fi"; busy: true } }
        Spec { cap: "busy on"; IconToggle { iconName: "wifi"; label: "Wi-Fi"; checked: true; busy: true } }
        Spec { cap: "pressed"; IconToggle { iconName: "moon"; label: "Night light"; down: true } }
        Spec { cap: "focus"; IconToggle { iconName: "plane"; label: "Airplane mode"; property string galleryRing: GalleryState.ringIconToggle } }
        Spec { cap: "focus on"; IconToggle { iconName: "moon"; label: "Night light"; checked: true; property string galleryRing: GalleryState.ringIconToggle } }
        Spec { cap: "disabled"; IconToggle { iconName: "plane"; label: "Airplane mode"; enabled: false } }
        Spec { cap: "disabled on"; IconToggle { iconName: "moon"; label: "Night light"; checked: true; enabled: false } }
    }
    Rule {}
    RowLayout {
        Layout.fillWidth: true
        spacing: Theme.space20
        Spec { cap: "danger"; IconToggle { iconName: "bell-off"; label: "Do not disturb"; checked: true; tone: "danger" } }
        Spec { cap: "success"; IconToggle { iconName: "leaf"; label: "Power saver"; checked: true; tone: "success" } }
        Spec { cap: "info"; IconToggle { iconName: "monitor"; label: "Cast"; checked: true; tone: "info" } }
        Spec { cap: "neutral"; IconToggle { iconName: "keyboard"; label: "On-screen keyboard"; checked: true; tone: "neutral" } }
        Rectangle { implicitWidth: 1; implicitHeight: 48; color: Theme.border; Layout.alignment: Qt.AlignTop }
        Spec { cap: "size 40"; IconToggle { iconName: "sun"; label: "Brightness"; size: 40; checked: true } }
        Spec { cap: "40 + detail"; IconToggle { iconName: "zap"; label: "Power profile"; size: 40; hasDetail: true } }
        Spec { cap: "size 32"; IconToggle { iconName: "mic"; label: "Microphone"; size: 32 } }
        Item { Layout.fillWidth: true }
    }
    Rule {}
    Sub { text: "Control-center grid · 2 × 4 on glass" }
    Backdrop {
        Layout.fillWidth: true
        implicitHeight: ccGlass.height + 2 * Theme.space24
        GlassPanel {
            id: ccGlass
            anchors.centerIn: parent
            width: 320
            height: ccGridDemo.implicitHeight + 2 * Theme.space12
            CcGrid {
                id: ccGridDemo
                x: Theme.space12; y: Theme.space12
                width: parent.width - 2 * Theme.space12
            }
        }
    }
    Note {
        text: "Row 1: on with detail, off with detail, on, off. Row 2: focused, on, busy with detail, disabled. "
            + "Clicking a toggle updates the caption line."
    }
}
