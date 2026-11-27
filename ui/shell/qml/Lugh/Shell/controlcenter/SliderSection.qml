// Control center › sliders: volume (chevron → sound drawer) and brightness.
// Each row: slider, its value ("64%", "Muted") in one right column, then
// the sound chevron (or its width, empty). M mutes on the volume slider.
import QtQuick
import Lugh.UI
import Lugh.Shell
import "icons.js" as Icons

Column {
    id: section

    property var cc
    readonly property alias soundChevron: soundChevron
    readonly property alias soundDrawer: soundDrawer
    // Height without the sound drawer (for the auto-fit).
    readonly property real restingHeight: volumeRow.height
        + (Services.display.brightnessAvailable ? spacing + brightnessRow.height : 0)

    spacing: Theme.space4

    component ValueLabel: Text {
        width: 44
        anchors.verticalCenter: parent.verticalCenter
        rightPadding: 2
        horizontalAlignment: Text.AlignRight
        font: Theme.typeCaptionTnum
        color: Theme.textMuted
        Accessible.ignored: true
    }
    function _percent(v) { return qsTr("%1%").arg(Math.round(v * 100)); }

    Item {
        id: volumeRow
        width: parent.width
        height: 32

        LevelSlider {
            id: volume
            readonly property var audio: Services.audio
            anchors.left: parent.left
            anchors.right: volumeValue.left
            anchors.verticalCenter: parent.verticalCenter
            level: audio.muted ? 0 : audio.volume
            iconName: Icons.volume(audio.volume, audio.muted)
            iconTooltip: audio.muted ? qsTr("Unmute") : qsTr("Mute")
            Accessible.name: qsTr("Volume")
            Accessible.description: volumeValue.text
            onMoved: {
                if (audio.muted && value > 0) audio.setMuted(false);
                audio.setVolume(value);
            }
            onIconClicked: audio.setMuted(!audio.muted)
            Keys.onPressed: event => {
                if (event.key === Qt.Key_M) {
                    audio.setMuted(!audio.muted);
                    event.accepted = true;
                }
            }
        }
        ValueLabel {
            id: volumeValue
            anchors.right: soundChevron.left
            text: volume.audio.muted ? qsTr("Muted") : section._percent(volume.audio.volume)
        }
        IconButton {
            id: soundChevron
            readonly property bool isOpen: section.cc.drawer === "sound"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            size: 28
            iconSize: 14
            iconName: isOpen ? "chevron-up" : "chevron-down"
            tooltip: isOpen ? qsTr("Hide outputs, apps and microphone") : qsTr("Outputs, apps and microphone")
            onClicked: isOpen ? section.cc.back(visualFocus) : section.cc.openPage("sound", visualFocus)
        }
    }
    SoundDrawer { id: soundDrawer; cc: section.cc; width: parent.width; visible: implicitHeight > 0.5 }

    Item {
        id: brightnessRow
        visible: Services.display.brightnessAvailable
        width: parent.width
        height: 32

        LevelSlider {
            anchors.left: parent.left
            anchors.right: brightnessValue.left
            anchors.verticalCenter: parent.verticalCenter
            level: Services.display.brightness
            from: 0.05
            iconName: "sun"
            Accessible.name: qsTr("Brightness")
            Accessible.description: brightnessValue.text
            onMoved: Services.display.setBrightness(value)
        }
        ValueLabel {
            id: brightnessValue
            anchors.right: parent.right
            anchors.rightMargin: soundChevron.width
            text: section._percent(Services.display.brightness)
        }
    }
}
