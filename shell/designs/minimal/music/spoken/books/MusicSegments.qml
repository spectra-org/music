pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../.."

// A series' books as segments: finished ones filled, the ones
// in progress half, the rest empty (counts, finished first). Over twelve
// books one bar with the same parts. Set the width.
//   books, finished, inProgress
Row {
    id: root

    property int books: 0
    property int finished: 0
    property int inProgress: 0

    readonly property int n: books > 12 ? 1 : Math.max(books, 0)

    spacing: n > 1 ? Look.space.xs - 1 : 0
    height: Look.mediaTrack

    Repeater {
        model: root.n

        Rectangle {
            id: seg
            required property int index
            // Of this segment: 0, 0.5 or 1 (one bar: the shares).
            readonly property real fill: root.n === 1 && root.books > 1 ? root.finished / root.books : index < root.finished ? 1 : index < root.finished + root.inProgress ? 0.5 : 0
            readonly property real half: root.n === 1 && root.books > 1 ? root.inProgress / root.books / 2 : 0
            width: (root.width - (root.n - 1) * root.spacing) / root.n
            height: root.height
            radius: height / 2
            color: Theme.surfaceContainerHighest
            clip: true

            Rectangle {
                width: parent.width * Math.min(1, seg.fill + seg.half)
                height: parent.height
                radius: parent.radius
                color: Theme.primary
            }
        }
    }
}
