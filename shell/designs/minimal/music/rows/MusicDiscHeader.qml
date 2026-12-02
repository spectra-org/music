import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The head of one disc on a multi-disc album page: a disc glyph, "Disc 2",
// the disc's subtitle when the server has one, its track count and
// length, and on hover a play button that plays just this disc.
//   disc:   the disc number
//   title:  its subtitle ("" = none)
//   tracks: how many tracks it has (shown ones)
//   length: their length in seconds
//   played()
Item {
    id: root

    property int disc: 1
    property string title: ""
    property int tracks: 0
    property real length: 0

    signal played

    implicitHeight: Look.control.lg

    HoverHandler {
        id: hover
    }

    Row {
        anchors.left: parent.left
        anchors.leftMargin: Look.space.sm
        anchors.right: tail.left
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        // Lines up with the track numbers below.
        Item {
            width: Look.control.sm
            height: Look.icon.md

            Icon {
                anchors.centerIn: parent
                name: "album"
                size: Look.icon.md
                color: Theme.onSurfaceVariant
            }
        }
        Label {
            id: name
            anchors.verticalCenter: parent.verticalCenter
            role: "bodyStrong"
            text: "Disc " + root.disc
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.title !== "" && !Music.hidden
            width: Math.min(implicitWidth, parent.width - name.width - Look.control.sm - 2 * parent.spacing)
            role: "body"
            color: Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: "· " + root.title
        }
    }

    Row {
        id: tail
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: [root.tracks + (root.tracks === 1 ? " track" : " tracks"), root.length > 0 ? Music.fmtLong(root.length) : ""].filter(s => s !== "").join(" · ")
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            opacity: hover.hovered || activeFocus ? 1 : 0
            size: "sm"
            icon: "play_arrow"
            accessibleName: "Play disc " + root.disc
            activeFocusOnTab: false
            onClicked: root.played()
        }
    }
}
