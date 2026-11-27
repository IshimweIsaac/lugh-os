// The launcher highlight's snappy spring (Theme.snappy*).
import QtQuick
import Lugh.UI

SpringAnimation {
    spring: Theme.snappySpring; damping: Theme.snappyDamping
    mass: Theme.snappyMass; epsilon: Theme.springEpsilon
}
