import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secTabs
    name: "tabs"
    title: "Tabs"
    caption: "Underline tabs; the 2 px accent line slides between tabs (fades under reduce motion)."

    GridLayout {
        columns: 2
        columnSpacing: Theme.space16
        rowSpacing: Theme.space12
        RowLabel { text: "current" }
        Tabs { model: ["General", "Network", "Privacy", "Updates"]; currentIndex: 0 }
        RowLabel { text: "focus" }
        Tabs {
            model: ["General", "Network", "Privacy", "Updates"]; currentIndex: 1
            property string galleryRing: "contentChildren.2.background.children.0"
        }
        RowLabel { text: "disabled" }
        Tabs { model: ["General", "Network", "Privacy"]; currentIndex: 2; enabled: false }
        RowLabel { text: "overflow" }
        Tabs {
            Layout.preferredWidth: 360
            model: ["Overview", "Processes", "Startup apps", "Services", "Bottles", "History"]
            _fadeColor: Theme.surface   // the tabs sit on the section's surface, not on bg
            currentIndex: 0
        }
    }
}
