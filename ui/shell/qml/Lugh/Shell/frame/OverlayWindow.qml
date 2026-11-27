// Full-screen overlay window (main.qml): mapped only while the surface is
// `shown`, keyboard exclusive while it `wantsKeyboard`, activated when it
// maps if `activateOnShow`.
import QtQuick
import org.kde.layershell 1.0 as LayerShell

LayerWindow {
    property bool activateOnShow: true

    onActiveScreen: true
    deferred: true
    visible: surface !== null && surface.shown === true
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
                               | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.keyboardInteractivity: surface && surface.wantsKeyboard
                                             ? LayerShell.Window.KeyboardInteractivityExclusive
                                             : LayerShell.Window.KeyboardInteractivityNone
    onVisibleChanged: if (visible && activateOnShow) requestActivate()
}
