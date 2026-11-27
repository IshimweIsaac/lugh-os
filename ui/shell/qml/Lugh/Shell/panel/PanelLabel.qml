// The panel's hover label: one glass capsule for the whole panel. It appears
// 300 ms after the pointer rests on an item (at once for keyboard focus) and
// then glides from item to item instead of fading out and in.
import QtQuick
import Lugh.UI

GlassPanel {
    id: label

    // The item the label is for (an item with a `label` and `centerX`), or null.
    property Item tile: null
    property Item hoverTile: null    // tile is under the pointer (else focused)
    property bool forced: false      // debug hover: show at once
    property bool suppressed: false  // a menu is open or the panel is hidden
    // The tile's resting centre x in panel coordinates.
    property real tileCx: 0

    readonly property string _live: tile ? tile.label : ""
    property bool _on: false
    property string _text: ""
    on_LiveChanged: if (_live !== "") _text = _live
    onTileChanged: {
        if (tile) {
            hideTimer.stop();
            if (_live !== "") _text = _live;
            if (_on) return;
            if (tile === hoverTile && !forced) showTimer.restart();
            else _on = true;
        } else {
            showTimer.stop();
            hideTimer.restart();
        }
    }
    Timer { id: showTimer; interval: 300; onTriggered: label._on = label.tile !== null }
    Timer { id: hideTimer; interval: 150; onTriggered: label._on = false }

    readonly property bool shown: _on && !suppressed && _text !== "" && (tile === null || _live !== "")
    readonly property bool glide: _on && visible && !Theme.reduceMotion
    readonly property real targetW: Math.min(260, Math.ceil(labelText.implicitWidth)) + 2 * 10
    property real w: targetW
    property real cx: tileCx
    Behavior on w { enabled: label.glide; LiquidSpring { epsilon: 0.1 } }
    Behavior on cx { enabled: label.glide; LiquidSpring { epsilon: 0.1 } }

    x: Math.round(Math.max(Theme.space4, Math.min(parent.width - w - Theme.space4, cx - w / 2)))
    width: Math.round(w)
    radius: height / 2
    elevation: "menu"
    opacity: shown ? 1 : 0
    visible: opacity > 0
    Behavior on opacity {
        NumberAnimation { duration: Theme.dur(Theme.durMicro); easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easeStandard }
    }
    Accessible.ignored: true

    Item {
        anchors.fill: parent
        clip: label.w !== label.targetW
        Text {
            id: labelText
            anchors.centerIn: parent
            width: Math.min(260, Math.ceil(implicitWidth))
            text: label._text
            font: Theme.typeCaption
            color: Theme.text
            elide: Text.ElideRight
            textFormat: Text.PlainText
            Accessible.ignored: true
        }
    }
}
