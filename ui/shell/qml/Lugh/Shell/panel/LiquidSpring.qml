// The panel's liquid spring (Theme.liquid*), for Behaviors and transitions.
import QtQuick
import Lugh.UI

SpringAnimation {
    spring: Theme.liquidSpring
    damping: Theme.liquidDamping
    mass: Theme.liquidMass
}
