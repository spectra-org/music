import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Lyrics look "strip": three lines under the controls, always there: the
// line before (dim), the current one (primary), the next. Plain lyrics: a
// note and "Show lyrics"; none: a dim "No lyrics" at the same height
// (nothing jumps). A click opens the full text (`opened`).
Surface {
    id: root

    signal opened

    readonly property int at: MusicLyrics.index
    readonly property var lines: MusicLyrics.lines

    height: MusicLook.lyricsStrip
    radius: Look.radiusNormal
    level: "high"
    bordered: false

    MouseArea {
        anchors.fill: parent
        enabled: MusicLyrics.status === "synced" || MusicLyrics.status === "plain"
        cursorShape: Qt.PointingHandCursor
        onClicked: root.opened()
    }

    Column {
        visible: MusicLyrics.synced
        anchors.centerIn: parent
        width: parent.width - 2 * Look.space.lg
        spacing: Look.space.xs / 2

        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "bodySmall"
            color: Theme.outline
            elide: Text.ElideRight
            text: root.at > 0 ? root.lines[root.at - 1].text : " "
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "headline"
            color: Theme.primary
            elide: Text.ElideRight
            text: root.at >= 0 ? root.lines[root.at].text : "…"
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "body"
            elide: Text.ElideRight
            text: root.at + 1 < root.lines.length ? root.lines[root.at + 1].text : " "
        }
    }

    Column {
        visible: MusicLyrics.status === "plain"
        anchors.centerIn: parent
        spacing: Look.space.sm

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "body"
            color: Theme.onSurfaceVariant
            text: "Lyrics aren't synced for this track"
        }
        Button {
            anchors.horizontalCenter: parent.horizontalCenter
            size: "sm"
            kind: "tonal"
            icon: "notes"
            text: "Show lyrics"
            onClicked: root.opened()
        }
    }

    Row {
        visible: !MusicLyrics.synced && MusicLyrics.status !== "plain"
        anchors.centerIn: parent
        spacing: Look.space.xs
        opacity: Look.stateLayer.disabled

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: "lyrics"
            size: Look.icon.md
            color: Theme.onSurfaceVariant
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "body"
            color: Theme.onSurfaceVariant
            text: MusicLyrics.status === "loading" ? "Looking for lyrics…" : MusicLyrics.status === "hidden" ? "Hidden while sharing" : "No lyrics"
        }
    }
}
