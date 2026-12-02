import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A full lyrics view over now playing (lyrics look "full"): back and
// "Lyrics" on top, the track as a row, the lyrics filling the rest, seek
// and controls at the bottom. Set width and height.
//   app:      the MusicApp
//   controls: seek and controls at the bottom
//   closeRequested()
Item {
    id: root

    property var app: null
    property bool controls: true
    property real dpr: 1

    signal closeRequested

    Item {
        id: header
        width: parent.width
        height: Look.control.md

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "arrow_back"
            accessibleName: "Back"
            onClicked: root.closeRequested()
        }
        Label {
            anchors.centerIn: parent
            role: "body"
            color: Theme.onSurfaceVariant
            text: "Lyrics"
        }
        IconButton {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            kind: "filled"
            icon: "lyrics"
            accessibleName: "Close the lyrics"
            onClicked: root.closeRequested()
        }
    }

    Row {
        id: trackRow
        y: header.height + Look.spacing
        width: parent.width
        spacing: Look.space.md

        MusicCover {
            anchors.verticalCenter: parent.verticalCenter
            width: Look.control.lg + Look.space.sm
            height: width
            item: Music.track
            dpr: root.dpr
            radius: Look.radiusSmall
        }
        MusicNowTitles {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - Look.control.lg - Look.space.sm - parent.spacing
            app: root.app
            role: "title"
        }
    }

    MusicLyricsView {
        anchors.top: trackRow.bottom
        anchors.topMargin: Look.spacing
        anchors.bottom: root.controls ? foot.top : parent.bottom
        anchors.bottomMargin: Look.spacing
        width: parent.width
        back: "Back to the cover"
        onBackRequested: root.closeRequested()
    }

    Column {
        id: foot
        visible: root.controls
        anchors.bottom: parent.bottom
        width: parent.width
        height: root.controls ? implicitHeight : 0
        spacing: Look.space.sm

        MusicSeek {
            width: parent.width
        }
        MusicControls {
            anchors.horizontalCenter: parent.horizontalCenter
            full: false
            size: "md"
        }
    }
}
