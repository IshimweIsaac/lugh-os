// Control center › dark-mode switch: snapshots `pop.panel` (grabToImage),
// applies the theme, and fades the old-theme snapshot out over the new one.
// Sits over the panel at its resting rect.
import QtQuick
import QtQuick.Window
import Lugh.UI
import Lugh.Shell

Image {
    id: snapshot

    property PopSurface pop
    property bool _busy: false

    // Switches the theme (ShellSettings.dark, mirrored into Theme).
    function setDark(on) {
        const apply = () => { ShellSettings.dark = on; Services.appearance.setDark(on); };
        if (_busy || Theme.dark === on) return;
        const p = pop.panel;
        if (!pop.settled || Theme.reduceMotion || p.width <= 0) { apply(); return; }
        const dpr = Screen.devicePixelRatio > 0 ? Screen.devicePixelRatio : 1;
        _busy = true;
        const ok = p.grabToImage(result => {
            snapshot.source = result.url;
            snapshot.opacity = 1;
            apply();
            fade.restart();
        }, Qt.size(Math.ceil(p.width * dpr), Math.ceil(p.height * dpr)));
        if (!ok) { _busy = false; apply(); }
    }

    x: pop.targetRect.x
    y: pop.targetRect.y
    width: pop.targetRect.width
    height: pop.targetRect.height
    opacity: 0
    visible: opacity > 0 && source.toString() !== ""
    cache: false
    smooth: true
    Accessible.ignored: true

    NumberAnimation {
        id: fade
        target: snapshot; property: "opacity"; from: 1; to: 0
        duration: Theme.dur(Theme.durLarge)
        easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easeStandard
        onFinished: { snapshot.source = ""; snapshot._busy = false; }
    }
}
