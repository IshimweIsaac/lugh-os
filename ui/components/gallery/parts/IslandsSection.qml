import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secIslands
    name: "islands"
    title: "Island"
    caption: "Floating glass capsules: the three bar islands, toasts and the OSD. 36 px tall, typeLabel text, "
        + "tabular numerals for live numbers. The width follows the content and springs when it changes: "
        + "click the center island to switch clock ↔ OSD."

    Backdrop {
        Layout.fillWidth: true
        implicitHeight: Theme.barHeight + islandStates.implicitHeight + 2 * Theme.space24
        BarIslands { width: parent.width; live: true }
        Flow {
            id: islandStates
            x: Theme.space24
            y: Theme.barHeight + Theme.space24
            width: parent.width - 2 * Theme.space24
            spacing: Theme.space24
            Spec {
                cap: "rest"; capColor: Theme.text
                Island {
                    text: "Clock"
                    Text { text: "Tue 10 · 02:20"; font: Theme.typeLabelTnum; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
                }
            }
            Spec {
                cap: "pressed"; capColor: Theme.text
                Island {
                    text: "Clock"; down: true
                    Text { text: "Tue 10 · 02:20"; font: Theme.typeLabelTnum; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
                }
            }
            Spec {
                cap: "active (panel open)"; capColor: Theme.text
                Island {
                    text: "Control center"; active: true
                    Icon { name: "wifi"; size: 16; anchors.verticalCenter: parent.verticalCenter }
                    Icon { name: "volume-2"; size: 16; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "64"; font: Theme.typeLabelTnum; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
                }
            }
            Spec {
                cap: "focus"; capColor: Theme.text
                Island {
                    text: "Lugh menu"
                    property string galleryRing: GalleryState.ringIsland
                    Icon { name: "flame"; size: 16; color: Theme.accentText; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "Files"; font: Theme.typeLabel; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
                }
            }
            Spec {
                cap: "muted text"; capColor: Theme.text
                Island {
                    text: "Media"
                    Icon { name: "music"; size: 16; color: Theme.textMuted; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "Umuhanzi w'Ijuru · Meddy"; font: Theme.typeLabel; color: Theme.textMuted; anchors.verticalCenter: parent.verticalCenter }
                }
            }
            Spec {
                cap: "OSD · not interactive"; capColor: Theme.text
                Island {
                    text: "Volume 64%"; interactive: false
                    Icon { name: "volume-2"; size: 16; anchors.verticalCenter: parent.verticalCenter }
                    Slider { compact: true; value: 0.64; width: 120; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "64"; font: Theme.typeLabelTnum; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
                }
            }
            Spec {
                cap: "OSD · caps lock"; capColor: Theme.text
                Island {
                    text: "Caps Lock on"; interactive: false
                    Icon { name: "lock"; size: 16; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "Caps Lock on"; font: Theme.typeLabel; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
                }
            }
            Spec {
                cap: "toast · 48 px, popover shadow"; capColor: Theme.text
                Island {
                    text: "Updates ready"; height: 48; elevation: "popover"
                    Icon { name: "bell"; size: 18; color: Theme.accentText; anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        Text { text: "Updates ready"; font: Theme.typeLabel; color: Theme.text }
                        Text { text: "12 packages · restart later"; font: Theme.typeCaption; color: Theme.textMuted }
                    }
                }
            }
            Spec {
                cap: "width spring: click"; capColor: Theme.text
                Island {
                    text: "Toggle the OSD"
                    onClicked: GalleryState.islandOsd = !GalleryState.islandOsd
                    Icon { name: GalleryState.islandOsd ? "sun" : "bell"; size: 16; anchors.verticalCenter: parent.verticalCenter }
                    Text {
                        text: GalleryState.islandOsd ? "Brightness · 80% · night light on" : "3 new"
                        font: Theme.typeLabelTnum; color: Theme.text
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
        }
    }
}
