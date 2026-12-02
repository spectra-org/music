import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The now-playing strip at the bottom of the narrow library:
// thumbnail, title and artist, previous / play / next, the queue button,
// a thin progress line along the bottom. A click on the strip opens now
// playing.
//   dpr: device pixel ratio
//   nowRequested(), queueRequested()
Surface {
    id: root

    property real dpr: 1

    signal nowRequested
    signal queueRequested

    height: MusicLook.mini
    radius: Look.radiusNormal
    level: "high"
    bordered: false

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: root.nowRequested()
    }

    MusicCover {
        id: thumb
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        width: Look.control.lg
        height: Look.control.lg
        item: Music.track
        dpr: root.dpr
        radius: Look.radiusSmall
    }

    Column {
        anchors.left: thumb.right
        anchors.leftMargin: Look.space.md
        anchors.right: controls.left
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter

        Label {
            width: parent.width
            role: "bodyStrong"
            elide: Text.ElideRight
            text: Music.hidden ? "Playing" : (Music.track?.title || "Unknown title")
        }
        Label {
            width: parent.width
            visible: text !== ""
            role: "bodySmall"
            color: Music.playerError !== "" ? Theme.error : Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: Music.playerError !== "" ? Music.playerErrorText : Music.hidden ? "" : (Music.track?.artist ?? "")
        }
    }

    Row {
        id: controls
        anchors.right: parent.right
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "skip_previous"
            iconFilled: true
            accessibleName: "Previous"
            onClicked: Music.prev()
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: "filled"
            icon: Music.playing ? "pause" : "play_arrow"
            accessibleName: Music.playing ? "Pause" : "Play"
            onClicked: Music.playPause()
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "skip_next"
            iconFilled: true
            accessibleName: "Next"
            onClicked: Music.next()
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "queue_music"
            accessibleName: "Queue"
            onClicked: root.queueRequested()
        }
    }

    // Progress along the bottom edge, inside the corners.
    Rectangle {
        x: root.radius / 2
        y: parent.height - height
        width: parent.width - root.radius
        height: Look.stroke.ring
        color: "transparent"

        Rectangle {
            width: Music.duration > 0 ? parent.width * Math.min(1, Music.position / Music.duration) : 0
            height: parent.height
            radius: height / 2
            color: Theme.primary
        }
    }
}
