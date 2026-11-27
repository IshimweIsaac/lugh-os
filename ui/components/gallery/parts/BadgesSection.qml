import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secBadges
    name: "badges"
    title: "Badge and Spinner"
    caption: "Badges pair a tone with a word or a count; a dot only marks “something new” next to a label. "
        + "Spinners are for actions in progress; content loads with Skeleton."

    GridLayout {
        columns: 6
        columnSpacing: Theme.space20
        rowSpacing: Theme.space12
        Cap { text: "" }
        Cap { text: "accent" }
        Cap { text: "neutral" }
        Cap { text: "danger" }
        Cap { text: "success" }
        Cap { text: "info" }
        RowLabel { text: "text" }
        Badge { text: "3" }
        Badge { tone: "neutral"; text: "Beta" }
        Badge { tone: "danger"; text: "12" }
        Badge { tone: "success"; text: "Saved" }
        Badge { tone: "info"; text: "New" }
        RowLabel { text: "count 99+" }
        Badge { text: "99+" }
        Badge { tone: "neutral"; text: "120" }
        Badge { tone: "danger"; text: "99+" }
        Badge { tone: "success"; text: "1" }
        Badge { tone: "info"; text: "42" }
        RowLabel { text: "dot" }
        Badge { dot: true }
        Badge { dot: true; tone: "neutral" }
        Badge { dot: true; tone: "danger" }
        Badge { dot: true; tone: "success" }
        Badge { dot: true; tone: "info" }
    }
    RowLayout {
        spacing: Theme.space24
        RowLabel { text: "on an icon" }
        Item {
            implicitWidth: 52; implicitHeight: 52
            AppIcon { anchors.centerIn: parent; size: 48; iconName: GalleryState.logoPath; fallbackText: "Lugh" }
            Badge { text: "4"; tone: "danger"; _outline: Theme.surface; x: parent.width - width + 4; y: -4 }
        }
        Item {
            implicitWidth: 52; implicitHeight: 52
            AppIcon { anchors.centerIn: parent; size: 48; iconName: "no-such-app"; fallbackText: "Mail" }
            Badge { dot: true; tone: "accent"; _outline: Theme.surface; x: parent.width - width + 2; y: -2 }
        }
    }
    Rule {}
    RowLayout {
        spacing: Theme.space24
        RowLabel { text: "Spinner" }
        Spinner { size: 12 }
        Spinner { size: 16 }
        Spinner { size: 20 }
        Spinner { size: 24; color: Theme.accentText }
        Spinner { size: 32; color: Theme.text }
        Rectangle {
            implicitWidth: 36; implicitHeight: 36; radius: Theme.radiusSm + 2
            color: Theme.accent
            Spinner { anchors.centerIn: parent; size: 16; color: Theme.onAccent }
        }
        Cap { text: "12 · 16 · 20 · 24 · 32 · on accent" }
    }
}
