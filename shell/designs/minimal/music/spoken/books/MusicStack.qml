pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../blocks"
import "../../.."
import "../.."

// A series' or a collection's covers stacked: up to three, each
// MusicLook.stackShare of the box, the first in front at the bottom left,
// the ones behind it up and to the right and darker. One item fills the
// box. Square: set the width.
//   items: the covers' items, front first; dpr
Item {
    id: root

    property var items: []
    property real dpr: 1

    readonly property int n: Math.min(3, items.length)
    readonly property real edge: n <= 1 ? width : Math.round(width * MusicLook.stackShare)
    readonly property real step: n <= 1 ? 0 : (width - edge) / (n - 1)

    height: width

    Repeater {
        // Back to front.
        model: root.items.slice(0, root.n).reverse()

        MusicCover {
            id: c
            required property var modelData
            required property int index
            // 0 = the backmost.
            readonly property int depth: root.n - 1 - index
            x: root.step * depth
            y: root.step * (root.n - 1 - depth)
            width: root.edge
            height: root.edge
            item: modelData
            dpr: root.dpr
            radius: root.n <= 1 ? Look.radiusNormal : Look.radiusSmall

            Rectangle {
                anchors.fill: parent
                visible: c.depth > 0
                radius: c.radius
                color: Theme.surfaceContainer
                opacity: MusicLook.stackDim * c.depth
            }
        }
    }
}
