// The notifications' liquid spring (Theme.liquid*), for enter and reflow.
import QtQuick
import Lugh.UI

SpringAnimation {
    spring: Theme.liquidSpring; damping: Theme.liquidDamping
    mass: Theme.liquidMass; epsilon: Theme.springEpsilon
}
