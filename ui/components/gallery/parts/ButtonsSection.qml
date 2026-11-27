import QtQuick
import QtQuick.Layouts
import Lugh.UI

Section {
    id: secButtons
    name: "buttons"
    title: "Button"
    caption: "Primary for the one main action, secondary for the rest, ghost in toolbars, danger for destructive actions. "
        + "Pressed scales to 0.98; loading swaps the icon for a spinner and keeps the width; disabled explains itself in a tooltip."

    GridLayout {
        columns: 6
        columnSpacing: Theme.space16
        rowSpacing: Theme.space12

        Cap { text: "" }
        Cap { text: "Rest" }
        Cap { text: "Pressed" }
        Cap { text: "Focus" }
        Cap { text: "Disabled" }
        Cap { text: "Loading" }

        RowLabel { text: "primary" }
        Button { variant: "primary"; text: "Install"; iconName: "download" }
        Button { variant: "primary"; text: "Install"; iconName: "download"; down: true }
        Button { variant: "primary"; text: "Install"; iconName: "download"; property string galleryRing: "background"; property int galleryRealFocus: 5 }
        Button { variant: "primary"; text: "Install"; iconName: "download"; enabled: false; disabledReason: "Already installed" }
        Button { variant: "primary"; text: "Install"; iconName: "download"; loading: true }

        RowLabel { text: "secondary" }
        Button { text: "Share"; iconName: "share" }
        Button { text: "Share"; iconName: "share"; down: true }
        Button { text: "Share"; iconName: "share"; property string galleryRing: "background" }
        Button { text: "Share"; iconName: "share"; enabled: false }
        Button { text: "Share"; iconName: "share"; loading: true }

        RowLabel { text: "ghost" }
        Button { variant: "ghost"; text: "Details" }
        Button { variant: "ghost"; text: "Details"; down: true }
        Button { variant: "ghost"; text: "Details"; property string galleryRing: "background" }
        Button { variant: "ghost"; text: "Details"; enabled: false }
        Button { variant: "ghost"; text: "Details"; loading: true }

        RowLabel { text: "danger" }
        Button { variant: "danger"; text: "Delete"; iconName: "trash-2" }
        Button { variant: "danger"; text: "Delete"; iconName: "trash-2"; down: true }
        Button { variant: "danger"; text: "Delete"; iconName: "trash-2"; property string galleryRing: "background" }
        Button { variant: "danger"; text: "Delete"; iconName: "trash-2"; enabled: false }
        Button { variant: "danger"; text: "Delete"; iconName: "trash-2"; loading: true }

        RowLabel { text: "sm" }
        Button { size: "sm"; variant: "primary"; text: "Apply" }
        Button { size: "sm"; text: "Copy"; iconName: "copy"; down: true }
        Button { size: "sm"; variant: "ghost"; text: "Undo"; property string galleryRing: "background" }
        Button { size: "sm"; variant: "danger"; text: "Remove"; enabled: false }
        Button { size: "sm"; text: "Retry"; iconName: "refresh-cw"; loading: true }
    }
    Rule {}
    RowLayout {
        spacing: Theme.space12
        RowLabel { text: "long label" }
        Button {
            Layout.maximumWidth: 240
            variant: "primary"
            iconName: "download"
            text: "Install Microsoft Office Professional Plus 2019"
        }
        Cap { text: "elides at its max width" }
    }
}
