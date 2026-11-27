import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secLists
    name: "lists"
    title: "ListRow"
    caption: "Settings lists, launcher results and pickers. Highlighted (keyboard-current) adds a left bar; "
        + "selected adds a check: tint plus a shape, never tint alone."

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "title" }
            ListRow { Layout.fillWidth: true; title: "Wi-Fi"; iconName: "wifi"; trailingText: "Home-5G"; showChevron: true }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "subtitle" }
            ListRow {
                Layout.fillWidth: true
                title: "Bluetooth"; subtitle: "2 devices connected"; iconName: "bluetooth"
                trailing: Component { Toggle { checked: true } }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "app icon" }
            ListRow { Layout.fillWidth: true; title: "Lugh Welcome"; subtitle: "Application · /usr/share/lugh"; appIcon: GalleryState.logoPath; trailingText: "Open" }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "icon missing" }
            ListRow { Layout.fillWidth: true; title: "Notepad++"; subtitle: "Windows app · bottle “Tools”"; appIcon: "notepad-plus-plus" }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "selected" }
            ListRow { Layout.fillWidth: true; title: "Light"; iconName: "sun"; selected: true }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "highlighted" }
            ListRow { Layout.fillWidth: true; title: "Terminal"; subtitle: "Application"; iconName: "terminal"; highlighted: true; trailingText: "Enter" }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "pressed" }
            ListRow { Layout.fillWidth: true; title: "Display"; iconName: "monitor"; showChevron: true; down: true }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "focus" }
            ListRow { Layout.fillWidth: true; title: "Sound"; iconName: "volume-2"; showChevron: true; property string galleryRing: "background" }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "danger" }
            ListRow { Layout.fillWidth: true; title: "Remove bottle"; iconName: "trash-2"; danger: true }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "disabled" }
            ListRow { Layout.fillWidth: true; title: "Printers"; subtitle: "The printing service isn’t running"; iconName: "printer"; enabled: false; showChevron: true }
        }
        RowLayout {
            Layout.fillWidth: true
            RowLabel { text: "long text" }
            ListRow {
                Layout.fillWidth: true
                title: "Adobe Photoshop CS6 Extended (32-bit) with the Camera Raw and Bridge plug-ins"
                subtitle: "Windows app · bottle “Creative Suite” · last opened three weeks ago from the Downloads folder"
                iconName: "image"
                trailingText: "1.8 GB on disk, compressed"
                showChevron: true
            }
        }
    }
}
