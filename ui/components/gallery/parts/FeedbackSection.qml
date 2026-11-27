import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secFeedback
    name: "feedback"
    title: "Skeleton, EmptyState and ErrorBanner"
    caption: "Loading content shimmers in place of what is coming; empty states offer one way forward; "
        + "errors give a plain cause and a recovery action."

    Sub { text: "Loading" }
    RowLayout {
        Layout.fillWidth: true
        spacing: Theme.space24
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Theme.space16
            Repeater {
                model: 3
                RowLayout {
                    required property int index
                    spacing: Theme.space12
                    Skeleton { implicitWidth: 36; implicitHeight: 36; radius: 18 }
                    ColumnLayout {
                        spacing: Theme.space8
                        Skeleton { implicitWidth: [180, 140, 200][index]; implicitHeight: 12 }
                        Skeleton { implicitWidth: [120, 96, 150][index]; implicitHeight: 10; radius: 5 }
                    }
                }
            }
        }
        Skeleton { Layout.preferredWidth: 220; Layout.preferredHeight: 132; radius: Theme.radiusMd }
    }
    Rule {}
    Sub { text: "Empty" }
    RowLayout {
        Layout.fillWidth: true
        spacing: Theme.space16
        Stage {
            Layout.fillWidth: true
            implicitHeight: 248
            EmptyState {
                anchors.centerIn: parent
                width: parent.width - 32
                iconName: "package"
                title: "No bottles yet"
                body: "Windows apps you install get their own bottle, so they can’t touch the rest of the system."
                actionText: "Install a Windows app"
            }
        }
        Stage {
            Layout.fillWidth: true
            implicitHeight: 248
            EmptyState {
                anchors.centerIn: parent
                width: parent.width - 32
                title: "No results for “qwertz”"
                body: "Try a shorter search, or check the spelling."
            }
        }
    }
    Rule {}
    Sub { text: "Error" }
    ErrorBanner {
        Layout.fillWidth: true
        text: "Couldn’t reach the update server. Check your connection."
        actionText: "Try again"
    }
    ErrorBanner {
        Layout.fillWidth: true
        text: "No Bluetooth adapter found."
        dismissible: false
    }
    ErrorBanner {
        Layout.fillWidth: true
        text: "“Photoshop” stopped responding while saving “poster-final-v3.psd”. Your last autosave from 09:12 is safe; "
            + "reopen the app to recover it, or send a report so we can look into it."
        actionText: "Reopen"
    }
}
