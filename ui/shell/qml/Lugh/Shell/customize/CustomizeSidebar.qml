// Customize sidebar: the title, a slot for the search field (wide layout) and
// the section list. ↑/↓ Home/End pick a section, Enter/→ jump to the content,
// typing starts a search. Collapses to icons when `compact`.
import QtQuick
import QtQuick.Layouts
import Lugh.UI

Item {
    id: sidebar

    property bool compact: false
    property var sections: []
    property var pages: []           // the page items, for match counts
    property int currentIndex: 0
    property bool searching: false
    // The list's focus came from the keyboard (shows the focus ring).
    property bool navKbd: true
    readonly property alias searchSlot: wideSearchSlot

    signal picked(string key)
    signal enterContent()
    signal typed(string text)

    function focusNav(reason) { nav.forceActiveFocus(reason ?? Qt.OtherFocusReason); }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Theme.space12
        anchors.topMargin: Theme.space16
        spacing: Theme.space12

        RowLayout {
            spacing: Theme.space12
            Layout.fillWidth: true
            Layout.leftMargin: sidebar.compact ? 0 : Theme.space4
            Layout.bottomMargin: Theme.space4

            Rectangle {
                implicitWidth: 36; implicitHeight: 36
                radius: 11
                color: Theme.selectedBg
                border.width: 1
                border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                Layout.alignment: sidebar.compact ? Qt.AlignHCenter : Qt.AlignLeft
                Icon { anchors.centerIn: parent; name: "sliders-horizontal"; size: 18; color: Theme.accentText }
            }
            ColumnLayout {
                visible: !sidebar.compact
                spacing: 0
                Layout.fillWidth: true
                Text {
                    text: qsTr("Customize")
                    font: Theme.typeTitle3
                    color: Theme.text
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                    Accessible.role: Accessible.Heading
                }
                Text {
                    text: qsTr("Make the desktop yours")
                    font: Theme.typeCaption
                    color: Theme.textMuted
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
        }

        Item {
            id: wideSearchSlot
            visible: !sidebar.compact
            Layout.fillWidth: true
            implicitHeight: 36
        }

        FocusScope {
            id: nav
            Layout.fillWidth: true
            Layout.fillHeight: true
            activeFocusOnTab: true
            Accessible.role: Accessible.PageTabList
            Accessible.name: qsTr("Sections")

            onActiveFocusChanged: if (!activeFocus) sidebar.navKbd = true
            Keys.onReleased: sidebar.navKbd = true
            Keys.onPressed: event => {
                const n = sidebar.sections.length;
                let i = -1;
                if (event.key === Qt.Key_Up) i = Math.max(0, sidebar.currentIndex - 1);
                else if (event.key === Qt.Key_Down) i = Math.min(n - 1, sidebar.currentIndex + 1);
                else if (event.key === Qt.Key_Home) i = 0;
                else if (event.key === Qt.Key_End) i = n - 1;
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Right) {
                    sidebar.enterContent();
                    event.accepted = true;
                    return;
                } else if (event.text.length === 1 && event.text > " "
                           && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {
                    sidebar.typed(event.text);
                    event.accepted = true;
                    return;
                }
                if (i < 0) return;
                event.accepted = true;
                sidebar.navKbd = true;
                sidebar.picked(sidebar.sections[i].key);
            }

            Flickable {
                anchors.fill: parent
                contentHeight: navCol.height
                clip: contentHeight > height
                interactive: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: navCol
                    width: parent.width
                    spacing: 2

                    Repeater {
                        model: sidebar.sections
                        NavButton {
                            required property var modelData
                            required property int index
                            width: navCol.width
                            text: modelData.title
                            iconName: modelData.icon
                            compact: sidebar.compact
                            current: !sidebar.searching && index === sidebar.currentIndex
                            matchCount: sidebar.searching ? sidebar.pages[index].count : -1
                            focusShown: nav.activeFocus && sidebar.navKbd
                                        && (sidebar.searching ? index === 0 : current)
                            onClicked: {
                                sidebar.navKbd = false;
                                nav.forceActiveFocus(Qt.MouseFocusReason);
                                sidebar.picked(modelData.key);
                            }
                        }
                    }
                }
            }
        }
    }
}
