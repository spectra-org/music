import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The music library when it has nothing to show: no daemon, off, no
// account (Add account is on the Accounts page), connecting, offline or an
// error (its kind in words, never server text), hidden while sharing, an
// empty library. Centred in its parent.
//   status: Music.status, or "hidden" | "empty"
//   error:  the error kind (offline, error)
Item {
    id: root

    property string status: Music.status
    property string error: Music.error

    readonly property var look: ({
            no_service: {
                icon: "power_off",
                title: "The music service isn't running",
                body: "It starts with the next play, or:",
                code: "spectra-music play"
            },
            off: {
                icon: "music_off",
                title: "Music is off",
                body: "Turn it on in music.toml (or [music] in config.toml):",
                code: "enable = true"
            },
            no_account: {
                icon: "person_add",
                title: "No music account yet",
                body: "Add your server under Accounts.",
                code: ""
            },
            connecting: {
                icon: "sync",
                title: "Connecting…",
                body: "",
                code: ""
            },
            offline: {
                icon: "cloud_off",
                title: "Offline",
                body: Music.errorText(root.error || "offline"),
                code: ""
            },
            error: {
                icon: "error",
                title: "Can't reach the music server",
                body: Music.errorText(root.error),
                code: ""
            },
            hidden: {
                icon: "visibility_off",
                title: "Hidden while sharing",
                body: "Titles and covers come back when the share ends.",
                code: ""
            },
            empty: {
                icon: "library_music",
                title: "Nothing here yet",
                body: "The server has no music in this list.",
                code: ""
            }
        })
    readonly property var cur: look[status] ?? look.error

    Column {
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * Look.padding, Look.fieldWidth + Look.space.xxl)
        spacing: Look.space.sm

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: root.cur.icon
            size: Look.icon.xl
            color: root.status === "error" ? Theme.error : Theme.onSurfaceVariant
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
            role: "body"
            color: Theme.onSurfaceVariant
            wrapMode: Text.Wrap
            text: root.cur.body
        }
        Rectangle {
            visible: root.cur.code !== ""
            anchors.horizontalCenter: parent.horizontalCenter
            width: code.implicitWidth + 2 * Look.space.md
            height: Look.control.sm
            radius: Look.radiusSmall
            color: Look.surfaceColor("high")

            Label {
                id: code
                anchors.centerIn: parent
                role: "bodyStrong"
                font.family: "monospace"
                color: Theme.onSurface
                text: root.cur.code
            }
        }
    }
}
