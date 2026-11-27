import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Lugh.UI

Section {
    id: secOverlays
    name: "overlays"
    title: "Dialog and Popover"
    caption: "Dialogs are modal: the scrim dims everything behind, Esc rejects, Enter accepts. While busy both actions "
        + "lock and the primary shows a spinner. Popovers open below their anchor, or above it from the dock."

    GridLayout {
        Layout.fillWidth: true
        columns: GalleryState.solo || secOverlays.width > 1300 ? 3 : 1
        columnSpacing: Theme.space24
        rowSpacing: Theme.space24

        // Dialog stages: wallpaper + scrim, dialog centered. Non-modal here so
        // three can be open at once; the stage draws the scrim instead.
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Theme.space8
            Cap { text: "Default · extra content" }
            Backdrop {
                id: dlgStage1
                Layout.fillWidth: true
                Layout.minimumWidth: 448
                implicitHeight: 312
                Rectangle { anchors.fill: parent; radius: parent.radius; color: Theme.scrim }
                Dialog {
                    parent: dlgStage1
                    modal: false; focus: false
                    visible: GalleryState.ready && secOverlays.shown
                    title: "Rename bottle"
                    text: "Bottle names appear in the launcher and in Settings."
                    primaryText: "Rename"
                    TextField { width: parent ? parent.width : 0; text: "Office tools"; iconName: "package" }
                }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Theme.space8
            Cap { text: "Danger · busy" }
            Backdrop {
                id: dlgStage2
                Layout.fillWidth: true
                Layout.minimumWidth: 448
                implicitHeight: 312
                Rectangle { anchors.fill: parent; radius: parent.radius; color: Theme.scrim }
                Dialog {
                    parent: dlgStage2
                    modal: false; focus: false
                    visible: GalleryState.ready && secOverlays.shown
                    title: "Delete “Photos”?"
                    text: "The bottle and the 3 apps in it are removed. This can’t be undone."
                    primaryText: "Delete"
                    danger: true
                    busy: true
                }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Theme.space8
            Cap { text: "Error · recovery" }
            Backdrop {
                id: dlgStage3
                Layout.fillWidth: true
                Layout.minimumWidth: 448
                implicitHeight: 312
                Rectangle { anchors.fill: parent; radius: parent.radius; color: Theme.scrim }
                Dialog {
                    parent: dlgStage3
                    modal: false; focus: false
                    visible: GalleryState.ready && secOverlays.shown
                    title: "Connect to “Home-5G”"
                    text: "Enter the password for this network."
                    primaryText: "Connect"
                    errorText: "The password is incorrect. Check it and try again."
                    TextField { width: parent ? parent.width : 0; text: "hunter22"; password: true; iconName: "lock" }
                }
            }
        }

        Repeater {
            model: 3
            ColumnLayout {
                required property int index
                Layout.fillWidth: true
                spacing: Theme.space8
                Cap { text: ["Popover · surface", "Popover · glass", "Popover · opens above (dock)"][index] }
                Rectangle {
                    id: popStage
                    Layout.fillWidth: true
                    implicitHeight: 312
                    radius: Theme.radiusMd
                    color: Theme.bg
                    border.width: 1
                    border.color: Theme.border
                    clip: true
                    Image {
                        anchors.fill: parent
                        anchors.margins: 1
                        visible: index > 0
                        source: Qt.resolvedUrl("../../../../branding/wallpapers/dawn-" + (Theme.dark ? "dark" : "light") + "-blur.jpg")
                        fillMode: Image.PreserveAspectCrop
                        sourceSize.width: 960
                    }
                    Item {
                        id: popAnchor
                        x: 24
                        y: index === 2 ? parent.height - 64 : 24
                        width: anchorBtn.width; height: anchorBtn.height
                        Button {
                            id: anchorBtn
                            visible: index === 0
                            text: "Quick settings"; iconName: "sliders-horizontal"
                        }
                        IconButton {
                            visible: index > 0
                            variant: "glass"; size: 44; iconSize: 20
                            iconName: index === 1 ? "wifi" : "folder"
                            tooltip: index === 1 ? "Wi-Fi" : "Files"
                            checkable: true; checked: true
                        }
                        Popover {
                            focus: false
                            glass: index > 0
                            closePolicy: T.Popup.NoAutoClose
                            visible: GalleryState.ready && secOverlays.shown
                            width: 300
                            y: index === 2 ? -implicitHeight - 8 : parent.height + 8
                            ColumnLayout {
                                width: 268
                                spacing: Theme.space8
                                Text {
                                    text: ["Quick settings", "Wi-Fi", "Recent files"][index]
                                    font: Theme.typeTitle3; color: Theme.text
                                }
                                Toggle { visible: index < 2; text: index === 0 ? "Night light" : "Use Wi-Fi"; checked: true }
                                Slider { visible: index === 0; Layout.fillWidth: true; iconName: "sun"; showValue: true; value: 0.7 }
                                ListRow { visible: index === 1; Layout.fillWidth: true; title: "Home-5G"; subtitle: "Connected · secured"; iconName: "wifi"; selected: true }
                                ListRow { visible: index === 1; Layout.fillWidth: true; title: "Café Lugh"; subtitle: "Open network"; iconName: "wifi-low" }
                                ListRow { visible: index === 2; Layout.fillWidth: true; title: "poster-final-v3.psd"; subtitle: "Pictures · 09:12"; iconName: "image" }
                                ListRow { visible: index === 2; Layout.fillWidth: true; title: "Quarterly report.odt"; subtitle: "Documents · yesterday"; iconName: "file-text" }
                                Text {
                                    visible: index === 0
                                    Layout.fillWidth: true
                                    text: "Warmer colors after sunset, until 07:00."
                                    font: Theme.typeCaption; color: Theme.textMuted; wrapMode: Text.Wrap
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
