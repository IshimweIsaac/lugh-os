import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secFields
    name: "fields"
    title: "TextField and SearchField"
    caption: "Inputs sit on surface2 with a hairline; focus turns the border accent and adds the ring for keyboard focus. "
        + "Errors say what is wrong and how to fix it, below the field."

    GridLayout {
        columns: 2
        columnSpacing: Theme.space16
        rowSpacing: Theme.space12
        RowLabel { text: "empty" }
        TextField { Layout.fillWidth: true; placeholderText: "Hostname"; iconName: "server" }
        RowLabel { text: "filled" }
        TextField { Layout.fillWidth: true; placeholderText: "Hostname"; iconName: "server"; text: "lugh-desktop"; clearable: true }
        RowLabel { text: "focus (Tab)" }
        TextField {
            Layout.fillWidth: true; placeholderText: "Hostname"; iconName: "server"; text: "lugh-desktop"
            property string galleryRing: "background"
            property int galleryRealFocus: 1
        }
        RowLabel { text: "password" }
        TextField { Layout.fillWidth: true; placeholderText: "Password"; iconName: "lock"; password: true; text: "correct horse battery" }
        RowLabel { text: "error"; Layout.alignment: Qt.AlignTop; Layout.topMargin: 10 }
        TextField {
            Layout.fillWidth: true; placeholderText: "Hostname"; iconName: "server"; text: "lugh desktop"
            errorText: "Use letters, digits and hyphens only. Spaces aren’t allowed in a hostname."
        }
        RowLabel { text: "disabled" }
        TextField { Layout.fillWidth: true; placeholderText: "Hostname"; iconName: "server"; text: "lugh-desktop"; enabled: false }
        RowLabel { text: "long text" }
        TextField { Layout.fillWidth: true; iconName: "link"; text: "https://downloads.example.org/releases/lugh-os/trixie/amd64/lugh-os-1.0-live-amd64.iso" }
    }
    Rule {}
    GridLayout {
        columns: 2
        columnSpacing: Theme.space16
        rowSpacing: Theme.space12
        RowLabel { text: "search" }
        SearchField { Layout.fillWidth: true; placeholderText: "Search settings" }
        RowLabel { text: "filled" }
        SearchField { Layout.fillWidth: true; text: "bluetooth" }
        RowLabel { text: "busy" }
        SearchField { Layout.fillWidth: true; text: "fire"; busy: true }
        RowLabel { text: "focus" }
        SearchField { Layout.fillWidth: true; placeholderText: "Search files"; property string galleryRing: "background" }
        RowLabel { text: "disabled" }
        SearchField { Layout.fillWidth: true; enabled: false }
    }
    Backdrop {
        Layout.fillWidth: true
        implicitHeight: 172
        GlassPanel {
            x: 24; y: 22
            width: parent.width - 48; height: 128
            radius: Theme.radiusXl
            elevation: "window"
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: Theme.space8
                spacing: 0
                SearchField { Layout.fillWidth: true; large: true; placeholderText: "Search apps, files and settings" }
                Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.glassBorder }
                SearchField { Layout.fillWidth: true; large: true; text: "firef"; busy: true }
            }
        }
    }
    Note { text: "Large (launcher) fields: transparent on glass, 20 px text; empty and busy." }
}
