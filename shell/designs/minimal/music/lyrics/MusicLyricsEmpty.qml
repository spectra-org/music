import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Lyrics when there are none to show: looking, none for this track
// (how to get some), hidden while sharing, off, nothing playing. Centred
// in its parent; `back` adds a button back to the cover.
//   status: MusicLyrics.status
//   back:   the label of a back button ("" = none)
//   backRequested()
Item {
    id: root

    property string status: MusicLyrics.status
    property string back: ""

    signal backRequested

    readonly property var look: ({
            loading: {
                icon: "lyrics",
                title: "Looking for lyrics…",
                body: ""
            },
            none: {
                icon: "lyrics",
                title: "No lyrics for this track",
                body: MusicLyrics.online ? "None on the server or on LRCLIB." : "Add .lrc files next to the music, or turn on [music.lyrics] online (LRCLIB)."
            },
            hidden: {
                icon: "visibility_off",
                title: "Hidden while sharing",
                body: ""
            },
            off: {
                icon: "lyrics",
                title: "Lyrics are off",
                body: "[music.lyrics] enable = true"
            },
            idle: {
                icon: "lyrics",
                title: "Nothing playing",
                body: ""
            }
        })
    readonly property var cur: look[status] ?? look.none

    Column {
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * Look.space.lg, Look.fieldWidth + Look.space.xxl)
        spacing: Look.space.sm

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: root.cur.icon
            size: Look.icon.xl
            color: Theme.onSurfaceVariant
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "title"
            wrapMode: Text.Wrap
            text: root.cur.title
        }
        Label {
            visible: text !== ""
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            wrapMode: Text.Wrap
            text: root.cur.body
        }
        Button {
            visible: root.back !== ""
            anchors.horizontalCenter: parent.horizontalCenter
            size: "sm"
            kind: "tonal"
            icon: "arrow_back"
            text: root.back
            onClicked: root.backRequested()
        }
    }
}
