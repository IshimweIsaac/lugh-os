// The notifications' short standard-eased animation (fades, slides).
import QtQuick
import Lugh.UI

NumberAnimation {
    duration: Theme.dur(Theme.durSmall)
    easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easeStandard
}
