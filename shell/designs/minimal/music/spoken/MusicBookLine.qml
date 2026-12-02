import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import "../../../../modules/music/spoken.js" as S

// The book under the chapter seek: "Book", a thin line
// of how far the whole book is, and "42 % · 6 h 51 min left". Set the width.
Item {
    id: root

    implicitHeight: Math.max(label.implicitHeight, Look.mediaTrack)

    Label {
        id: label
        anchors.verticalCenter: parent.verticalCenter
        role: "caption"
        color: Theme.onSurfaceVariant
        text: "Book"
    }
    Rectangle {
        anchors.left: label.right
        anchors.leftMargin: Look.space.sm
        anchors.right: left.left
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        height: Look.stroke.ring
        radius: height / 2
        color: Theme.surfaceContainerHighest

        Rectangle {
            width: parent.width * Music.spoken.bookFrac
            height: parent.height
            radius: parent.radius
            color: Theme.onSurfaceVariant
        }
    }
    Label {
        id: left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        role: "caption"
        tabular: true
        color: Theme.onSurfaceVariant
        text: S.pct(Music.spoken.bookFrac) + " · " + S.left(Music.spoken.bookLeft)
    }
}
