import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secTokens
    name: "tokens"
    title: "Foundations"
    caption: "Color, contrast, type, radius and spacing tokens from Theme.qml, read live. Hex values are what QML "
        + "actually resolves, so a token that fails to apply shows up here."

    Sub { text: "Color" }
    Flow {
        Layout.fillWidth: true
        spacing: Theme.space16
        Repeater {
            model: ["bg", "surface", "surface2", "surface3", "border", "text", "textMuted",
                    "accent", "onAccent", "accentText", "success", "danger", "onDanger",
                    "info", "warning", "warningFill"]
            Swatch { required property string modelData; token: modelData }
        }
    }

    Rule {}
    Sub { text: "Contrast (WCAG 2.x, live)" }
    Note { text: "Text pairs need 4.5:1, the focus ring 3:1 against what it sits on. The full matrix (every accent, glass over the wallpaper) is scripts/check-contrast.py." }
    Flow {
        Layout.fillWidth: true
        spacing: Theme.space12
        PairChip { fg: Theme.text; bgc: Theme.bg; label: "text / bg" }
        PairChip { fg: Theme.textMuted; bgc: Theme.bg; label: "textMuted / bg" }
        PairChip { fg: Theme.textMuted; bgc: Theme.surface2; label: "textMuted / surface2" }
        PairChip { fg: Theme.accentText; bgc: Theme.surface; label: "accentText / surface" }
        PairChip { fg: Theme.onAccent; bgc: Theme.accent; label: "onAccent / accent" }
        PairChip { fg: Theme.onDanger; bgc: Theme.danger; label: "onDanger / danger" }
        PairChip { fg: Theme.danger; bgc: Theme.surface; label: "danger / surface" }
        PairChip { fg: Theme.bg; bgc: Theme.text; label: "tooltip (bg / text)" }
        PairChip { fg: Theme.focusRing; bgc: Theme.bg; label: "focus ring / bg"; need: 3 }
    }

    Rule {}
    RowLayout {
        Layout.fillWidth: true
        spacing: Theme.space48

        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: true
            spacing: Theme.space12
            Sub { text: "Type scale (Inter)" }
            Repeater {
                model: [
                    { n: "typeDisplay", s: "34 / 600", f: Theme.typeDisplay },
                    { n: "typeTitle1", s: "26 / 600", f: Theme.typeTitle1 },
                    { n: "typeTitle2", s: "20 / 600", f: Theme.typeTitle2 },
                    { n: "typeTitle3", s: "16 / 600", f: Theme.typeTitle3 },
                    { n: "typeBody", s: "14 / 400", f: Theme.typeBody },
                    { n: "typeBodyStrong", s: "14 / 550", f: Theme.typeBodyStrong },
                    { n: "typeCaption", s: "12 / 450", f: Theme.typeCaption },
                    { n: "typeMono", s: "13 / 400", f: Theme.typeMono }
                ]
                RowLayout {
                    required property var modelData
                    spacing: Theme.space16
                    Layout.fillWidth: true
                    ColumnLayout {
                        spacing: 0
                        Layout.preferredWidth: 120
                        Layout.alignment: Qt.AlignVCenter
                        Text { text: modelData.n; font: Theme.typeCaption; color: Theme.text }
                        Text { text: modelData.s; font: Theme.typeCaption; color: Theme.textMuted }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: modelData.n === "typeMono" ? "systemctl --user status lugh-shell"
                            : "Light for every surface, 0123456789"
                        font: modelData.f
                        color: Theme.text
                        elide: Text.ElideRight
                    }
                }
            }
        }

        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 520
            spacing: Theme.space12
            Sub { text: "Radius" }
            RowLayout {
                spacing: Theme.space16
                Repeater {
                    model: [["radiusSm", Theme.radiusSm], ["radiusMd", Theme.radiusMd],
                            ["radiusLg", Theme.radiusLg], ["radiusXl", Theme.radiusXl],
                            ["radiusFull", Theme.radiusFull]]
                    ColumnLayout {
                        required property var modelData
                        spacing: Theme.space4
                        Rectangle {
                            implicitWidth: 72; implicitHeight: 56
                            radius: modelData[1]
                            color: Theme.surface2
                            border.width: 1
                            border.color: Theme.border
                        }
                        Cap { text: modelData[0] + "  " + (modelData[1] > 100 ? "full" : modelData[1]) }
                    }
                }
            }
            Sub { text: "Spacing"; Layout.topMargin: Theme.space12 }
            Repeater {
                model: [2, 4, 8, 12, 16, 20, 24, 32, 40, 48, 64]
                RowLayout {
                    required property int modelData
                    spacing: Theme.space12
                    Cap { text: "space" + modelData; Layout.preferredWidth: 64 }
                    Rectangle {
                        implicitWidth: modelData * 4
                        implicitHeight: 8
                        radius: 2
                        color: Theme.accent
                        opacity: 0.85
                    }
                    Cap { text: modelData + " px" }
                }
            }
        }
    }
}
