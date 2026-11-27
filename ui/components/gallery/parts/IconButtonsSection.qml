import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secIconButtons
    name: "iconbuttons"
    title: "IconButton"
    caption: "Icon-only buttons always carry a tooltip, which is also their accessible name. Checked is the selected "
        + "state: accent tint, accent icon and an accent hairline."

    GridLayout {
        columns: 7
        columnSpacing: Theme.space20
        rowSpacing: Theme.space12
        Cap { text: "" }
        Cap { text: "Rest" }
        Cap { text: "Pressed" }
        Cap { text: "Checked" }
        Cap { text: "Focus" }
        Cap { text: "Disabled" }
        Cap { text: "Badge" }

        RowLabel { text: "ghost" }
        IconButton { iconName: "settings"; tooltip: "Settings" }
        IconButton { iconName: "settings"; tooltip: "Settings"; down: true }
        IconButton { iconName: "bell-off"; tooltip: "Do not disturb"; checkable: true; checked: true }
        IconButton { iconName: "settings"; tooltip: "Settings"; property string galleryRing: "background.children.0" }
        IconButton { iconName: "settings"; tooltip: "Settings"; enabled: false; disabledReason: "Locked by policy" }
        IconButton { iconName: "bell"; tooltip: "Notifications"; badge: 3 }

        RowLabel { text: "filled" }
        IconButton { variant: "filled"; iconName: "search"; tooltip: "Search" }
        IconButton { variant: "filled"; iconName: "search"; tooltip: "Search"; down: true }
        IconButton { variant: "filled"; iconName: "pin"; tooltip: "Pin"; checkable: true; checked: true }
        IconButton { variant: "filled"; iconName: "search"; tooltip: "Search"; property string galleryRing: "background.children.0" }
        IconButton { variant: "filled"; iconName: "search"; tooltip: "Search"; enabled: false }
        IconButton { variant: "filled"; iconName: "bell"; tooltip: "Notifications"; badge: 120 }

        RowLabel { text: "glass 44" }
        IconButton { variant: "glass"; size: 44; iconSize: 20; iconName: "wifi"; tooltip: "Wi-Fi" }
        IconButton { variant: "glass"; size: 44; iconSize: 20; iconName: "wifi"; tooltip: "Wi-Fi"; down: true }
        IconButton { variant: "glass"; size: 44; iconSize: 20; iconName: "wifi"; tooltip: "Wi-Fi"; checkable: true; checked: true }
        IconButton { variant: "glass"; size: 44; iconSize: 20; iconName: "wifi"; tooltip: "Wi-Fi"; property string galleryRing: "background.children.0" }
        IconButton { variant: "glass"; size: 44; iconSize: 20; iconName: "wifi"; tooltip: "Wi-Fi"; enabled: false }
        IconButton { variant: "glass"; size: 44; iconSize: 20; iconName: "bell"; tooltip: "Notifications"; badge: 7 }

        RowLabel { text: "accent" }
        IconButton { variant: "accent"; iconName: "plus"; tooltip: "New" }
        IconButton { variant: "accent"; iconName: "plus"; tooltip: "New"; down: true }
        IconButton { variant: "accent"; iconName: "plus"; tooltip: "New"; checkable: true; checked: true }
        IconButton { variant: "accent"; iconName: "plus"; tooltip: "New"; property string galleryRing: "background.children.0" }
        IconButton { variant: "accent"; iconName: "plus"; tooltip: "New"; enabled: false }
        IconButton { variant: "accent"; iconName: "mail"; tooltip: "Mail"; badge: 99 }
    }
}
