// Customize footer: "changes apply right away", and Reset all to defaults
// with a confirm step (Cancel / Reset), then "Defaults restored" for 2.5 s.
import QtQuick
import QtQuick.Layouts
import Lugh.UI
import Lugh.Shell

Item {
    id: footer

    property bool confirming: false
    property bool compact: false
    property int pad: Theme.space24
    property bool restored: false

    height: 60

    onConfirmingChanged: {
        if (confirming) {
            restored = false;
            cancelBtn.forceActiveFocus(Qt.TabFocusReason);
        } else if (cancelBtn.activeFocus || confirmBtn.activeFocus) {
            resetBtn.forceActiveFocus(Qt.TabFocusReason);
        }
    }
    Timer { id: restoredTimer; interval: 2500; onTriggered: footer.restored = false }

    Rectangle { width: parent.width; height: 1; color: Theme.glassBorder }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: footer.pad
        anchors.rightMargin: Theme.space16
        spacing: Theme.space8

        Icon {
            name: footer.confirming ? "rotate-ccw" : footer.restored ? "circle-check" : "check"
            size: 16
            color: footer.confirming ? Theme.danger : footer.restored ? Theme.success : Theme.textMuted
        }
        Text {
            text: footer.confirming ? qsTr("Reset every customization to its default?")
                : footer.restored ? qsTr("Defaults restored")
                : qsTr("Changes apply right away and are kept")
            font: footer.confirming ? Theme.typeBodyStrong : Theme.typeCaption
            color: footer.confirming ? Theme.text : Theme.textMuted
            elide: Text.ElideRight
            Layout.fillWidth: true
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
        Button {
            id: resetBtn
            visible: !footer.confirming
            text: footer.compact ? qsTr("Reset all") : qsTr("Reset all to defaults")
            iconName: "rotate-ccw"
            variant: "ghost"
            size: "sm"
            onClicked: footer.confirming = true
        }
        Button {
            id: cancelBtn
            visible: footer.confirming
            text: qsTr("Cancel")
            variant: "ghost"
            size: "sm"
            onClicked: footer.confirming = false
        }
        Button {
            id: confirmBtn
            visible: footer.confirming
            text: qsTr("Reset")
            variant: "danger"
            size: "sm"
            onClicked: {
                ShellSettings.reset();
                footer.confirming = false;
                footer.restored = true;
                restoredTimer.restart();
                resetBtn.forceActiveFocus(Qt.TabFocusReason);
            }
        }
    }
}
