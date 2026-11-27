import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secIcons
    name: "icons"
    title: "Icon and AppIcon"
    caption: "Symbolic icons are Lucide glyphs at 16, 20 and 24 px, colored by token. App icons resolve "
        + "theme names, paths and URLs; wide art sits on a plate, and missing icons fall back to a letter."

    Repeater {
        model: [16, 20, 24]
        RowLayout {
            id: iconRow
            required property int modelData
            spacing: Theme.space16
            RowLabel { text: iconRow.modelData + " px" }
            Repeater {
                model: ["wifi", "volume-2", "battery-medium", "bluetooth", "bell", "search",
                        "shield", "folder", "settings", "power", "moon", "download"]
                Item {
                    required property string modelData
                    implicitWidth: 28; implicitHeight: 28
                    Icon { anchors.centerIn: parent; name: parent.modelData; size: iconRow.modelData }
                }
            }
        }
    }
    RowLayout {
        spacing: Theme.space16
        RowLabel { text: "tokens" }
        Icon { name: "circle-check"; color: Theme.text }
        Icon { name: "circle-check"; color: Theme.textMuted }
        Icon { name: "circle-check"; color: Theme.accentText }
        Icon { name: "circle-check"; color: Theme.success }
        Icon { name: "circle-alert"; color: Theme.danger }
        Icon { name: "info"; color: Theme.info }
        Icon { name: "triangle-alert"; color: Theme.warning }
        Cap { text: "text · muted · accentText · success · danger · info · warning" }
    }
    Rule {}
    GridLayout {
        columns: 6
        columnSpacing: Theme.space24
        rowSpacing: Theme.space8
        Repeater {
            model: [
                { i: "firefox", f: "Firefox", c: "theme name" },
                { i: "utilities-terminal", f: "Terminal", c: "theme name" },
                { i: GalleryState.logoPath, f: "Lugh", c: "absolute path" },
                { i: GalleryState.wideArtUrl, f: "Wallpaper", c: "wide (plate)" },
                { i: "no-such-app", f: "Bottles", c: "missing → letter" },
                { i: "no-such-app", f: "", c: "no name → glyph" }
            ]
            ColumnLayout {
                required property var modelData
                spacing: Theme.space8
                AppIcon { Layout.alignment: Qt.AlignHCenter; size: 48; iconName: modelData.i; fallbackText: modelData.f }
                Cap { Layout.alignment: Qt.AlignHCenter; text: modelData.c }
            }
        }
    }
    RowLayout {
        spacing: Theme.space16
        RowLabel { text: "sizes" }
        Repeater {
            model: [16, 24, 32, 48, 64]
            AppIcon { required property int modelData; size: modelData; iconName: GalleryState.logoPath; Layout.alignment: Qt.AlignBottom }
        }
        Repeater {
            model: [24, 32, 48]
            AppIcon { required property int modelData; size: modelData; iconName: "no-such-app"; fallbackText: "Steam"; Layout.alignment: Qt.AlignBottom }
        }
    }
}
