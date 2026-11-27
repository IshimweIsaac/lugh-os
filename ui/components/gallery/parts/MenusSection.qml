import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Lugh.UI

Section {
    id: secMenus
    name: "menus"
    title: "Menu, MenuItem and Tooltip"
    caption: "Menus line labels up when any item has an icon or a check. Row 2 is highlighted (arrow keys), "
        + "“Copy path” pressed, “Rename” disabled. Tooltips use inverted colors."

    Stage {
        id: menuStage
        Layout.fillWidth: true
        implicitHeight: 330

        // One Menu only: Qt keeps a single top-level Menu open per
        // window (opening a second closes the first).
        Menu {
            id: richMenu
            parent: menuStage
            x: 20; y: 20
            focus: false
            closePolicy: T.Popup.NoAutoClose
            visible: secMenus.shown
            MenuItem { text: "Open"; iconName: "folder-open"; shortcutText: "Ctrl+O" }
            MenuItem { text: "Open with…"; iconName: "app-window"; highlighted: true }
            MenuItem { text: "Copy path"; iconName: "copy"; shortcutText: "Ctrl+Shift+C"; down: true }
            MenuSeparator {}
            MenuItem { text: "Show hidden files"; checkable: true; checked: true; shortcutText: "Ctrl+H" }
            MenuItem { text: "Sort by date"; checkable: true }
            MenuItem { text: "Rename"; iconName: "pencil"; shortcutText: "F2"; enabled: false }
            Menu { title: "Move to workspace"; MenuItem { text: "Workspace 1" } }
            MenuSeparator {}
            MenuItem { text: "Move to Trash"; iconName: "trash-2"; shortcutText: "Del"; danger: true }
        }
        // tooltips, anchored to real buttons
        IconButton {
            id: tipAnchor1
            x: 400; y: 120
            variant: "filled"; iconName: "settings"; tooltip: "Settings"
            Tooltip { text: "Settings"; delay: 0; visible: GalleryState.ready && secMenus.shown; closePolicy: T.Popup.NoAutoClose }
        }
        IconButton {
            x: parent.width - 180; y: 250
            variant: "filled"; iconName: "shield-alert"; tooltip: "Quarantined"
            Tooltip {
                text: "Quarantined: this app came from an unknown source, so it runs without network access."
                delay: 0; visible: GalleryState.ready && secMenus.shown; closePolicy: T.Popup.NoAutoClose
            }
        }
    }
}
