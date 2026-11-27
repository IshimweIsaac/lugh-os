// AuthCapsule's message capsule: error / info / Caps Lock lines in a small
// capsule that glides out from under the main one (clipped at its top edge).
import QtQuick

Item {
    id: root

    // [{kind: "error" | "info" | "caps", icon, text}], latched by the host so
    // the text stays while the capsule glides away.
    property var messages: []
    property bool shown: false
    property int maxWidth: 400
    property bool ready: false
    readonly property bool animating: messageSlide.running

    width: maxWidth
    height: message.height + Theme.space8 + 2
    clip: true
    visible: message.opacity > 0

    Rectangle {
        id: message
        anchors.horizontalCenter: parent.horizontalCenter
        width: messageColumn.implicitWidth + Theme.space12 * 2
        height: messageColumn.implicitHeight + Theme.space8 * 2
        radius: Math.min(height / 2, Theme.space16)
        // Near-opaque so danger / warning text stays AA on any wallpaper.
        color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, 0.92)
        border.width: 1
        border.color: Theme.glassBorder
        antialiasing: true

        y: root.shown || Theme.reduceMotion ? Theme.space8 : -height
        opacity: root.shown ? 1 : 0

        Behavior on y {
            enabled: root.ready && !Theme.reduceMotion
            SpringAnimation {
                id: messageSlide
                spring: Theme.liquidSpring; damping: Theme.liquidDamping
                mass: Theme.liquidMass; epsilon: Theme.springEpsilon
            }
        }
        Behavior on opacity {
            enabled: root.ready
            NumberAnimation {
                duration: Theme.dur(Theme.durSmall)
                easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easeStandard
            }
        }

        Column {
            id: messageColumn
            anchors.centerIn: parent
            spacing: Theme.space4

            Repeater {
                model: root.messages
                delegate: Row {
                    id: line
                    required property var modelData
                    spacing: Theme.space8
                    Accessible.role: modelData.kind === "error" ? Accessible.AlertMessage : Accessible.StaticText
                    Accessible.name: modelData.text

                    Icon {
                        name: line.modelData.icon
                        size: 14
                        color: line.modelData.kind === "error" ? Theme.danger
                             : line.modelData.kind === "info" ? Theme.info : Theme.warning
                        // Centered on the first line of a wrapped message.
                        y: Math.round((lineText.implicitHeight / Math.max(1, lineText.lineCount) - height) / 2)
                    }
                    Text {
                        id: lineText
                        width: Math.min(implicitWidth, root.maxWidth - Theme.space12 * 2 - 14 - Theme.space8)
                        text: line.modelData.text
                        font: Theme.typeLabel
                        color: line.modelData.kind === "error" ? Theme.danger : Theme.text
                        wrapMode: Text.Wrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                        Accessible.ignored: true
                    }
                }
            }
        }
    }
}
