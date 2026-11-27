// The page header: title, intro, state legend and the live Theme switches.
import QtQuick
import QtQuick.Layouts
import Lugh.UI

Rectangle {
    id: headerBar
    property int margin
    Layout.fillWidth: true
    visible: !GalleryState.solo
    implicitHeight: header.implicitHeight + 2 * Theme.space40
    color: Theme.surface
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.border }

    RowLayout {
        id: header
        x: headerBar.margin
        y: Theme.space40
        width: headerBar.width - 2 * headerBar.margin
        spacing: Theme.space40

        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: Theme.space8

            RowLayout {
                spacing: Theme.space12
                Image {
                    source: GalleryState.logoUrl
                    sourceSize: Qt.size(32, 32)
                    Layout.preferredWidth: 32
                    Layout.preferredHeight: 32
                }
                Text {
                    text: "LUGH OS  ·  DESIGN SYSTEM"
                    font.family: Theme.fontUi
                    font.pixelSize: 12
                    font.weight: 600
                    font.letterSpacing: 1.4
                    color: Theme.accentText
                }
            }
            Text {
                text: "LughUI component gallery"
                font: Theme.typeDisplay
                color: Theme.text
                Layout.topMargin: Theme.space4
            }
            Text {
                Layout.fillWidth: true
                Layout.maximumWidth: 760
                text: "Every component in Lugh.UI, in every state it supports, drawn from the live Theme tokens. "
                    + "Use it as the reference when building shell surfaces and apps, and as the source of the "
                    + "light/dark screenshot and contrast checks."
                font: Theme.typeBody
                lineHeight: Theme.lineBody
                color: Theme.textMuted
                wrapMode: Text.Wrap
            }
            Flow {
                Layout.fillWidth: true
                Layout.topMargin: Theme.space12
                spacing: Theme.space8
                Repeater {
                    model: ["Rest", "Pressed", "Focus", "Selected", "Disabled", "Loading", "Empty", "Error"]
                    Rectangle {
                        required property string modelData
                        implicitWidth: chipText.implicitWidth + 20
                        implicitHeight: 24
                        radius: 12
                        color: Theme.surface2
                        Text {
                            id: chipText
                            anchors.centerIn: parent
                            text: parent.modelData
                            font: Theme.typeCaption
                            color: Theme.text
                        }
                    }
                }
                Text {
                    height: 24
                    verticalAlignment: Text.AlignVCenter
                    text: "Hover needs a pointer: open main.qml and move over any control."
                    font: Theme.typeCaption
                    color: Theme.textMuted
                }
            }
        }

        // Live switches: these are real Lugh.UI controls driving Theme.
        Rectangle {
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 380
            implicitHeight: switches.implicitHeight + 2 * Theme.space20
            radius: Theme.radiusLg
            color: Theme.bg
            border.width: 1
            border.color: Theme.border

            ColumnLayout {
                id: switches
                x: Theme.space20; y: Theme.space20
                width: parent.width - 2 * Theme.space20
                spacing: Theme.space12

                RowLayout {
                    Layout.fillWidth: true
                    Text { text: "Theme"; font: Theme.typeBodyStrong; color: Theme.text; Layout.fillWidth: true }
                    SegmentedControl {
                        implicitWidth: 200
                        model: [{ text: "Light", iconName: "sun" }, { text: "Dark", iconName: "moon" }]
                        currentIndex: Theme.dark ? 1 : 0
                        onActivated: i => Theme.dark = i === 1
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Theme.space8
                    Text { text: "Accent"; font: Theme.typeBodyStrong; color: Theme.text; Layout.fillWidth: true }
                    Repeater {
                        model: Theme.accentNames
                        Rectangle {
                            id: swatchBtn
                            required property string modelData
                            readonly property bool current: Theme.accentName === modelData
                            implicitWidth: 28; implicitHeight: 28
                            radius: 14
                            color: Theme.accentSwatch(modelData)
                            border.width: current ? 2 : 1
                            border.color: current ? Theme.text : Qt.rgba(0, 0, 0, 0.15)
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: modelData
                            Accessible.checked: current
                            Icon {
                                anchors.centerIn: parent
                                visible: swatchBtn.current
                                name: "check"
                                size: 14
                                color: GalleryState.contrast(swatchBtn.color, Qt.rgba(1, 1, 1, 1)) > 3 ? Qt.rgba(1, 1, 1, 1) : Qt.rgba(0.08, 0.08, 0.075, 1)
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Theme.accentName = swatchBtn.modelData
                            }
                        }
                    }
                }
                Toggle {
                    text: "Reduce motion"
                    checked: Theme.reduceMotion
                    onToggled: Theme.reduceMotion = checked
                }
                Toggle {
                    text: "Shell transparency"
                    checked: Theme.transparency
                    onToggled: Theme.transparency = checked
                }
                Toggle {
                    text: "Liquid panel open"
                    checked: GalleryState.liquidOpen
                    onToggled: GalleryState.liquidOpen = checked
                }
                Text {
                    text: (Theme.dark ? "Dark" : "Light") + " · " + Theme.accentName
                        + (Theme.reduceMotion ? " · reduce motion" : "")
                        + (Theme.transparency ? "" : " · opaque glass")
                    font: Theme.typeCaption
                    color: Theme.textMuted
                }
            }
        }
    }
}
