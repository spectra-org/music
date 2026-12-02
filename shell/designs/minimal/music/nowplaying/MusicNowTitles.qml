import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The playing track's title, star, and artist · album as links: the
// artist opens its page, the album its page. A player error is said under
// it. Hidden: "Playing", nothing else. A book: the chapter as
// the title, the book and its author under it (a link to the book); an
// episode: its show (a link to the show); no star. Set the width.
//   app:   the MusicApp (router), or null (no links)
//   role:  the title's type role (headline; title in small places)
//   star:  show the star button
Item {
    id: root

    property var app: null
    property string role: "headline"
    property bool star: true

    readonly property var track: Music.track
    readonly property bool starred: Music.isStarred(track)
    readonly property bool spoken: Music.spoken.active
    // An episode's show: its id before "~".
    readonly property string showId: (track?.id ?? "").split("~")[0]

    visible: track !== null
    implicitHeight: Math.max(titles.implicitHeight, Look.control.md)

    Column {
        id: titles
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - (starButton.visible ? starButton.width + Look.space.sm : 0)
        spacing: Look.space.xs / 2

        Label {
            width: parent.width
            role: root.role
            elide: Text.ElideRight
            text: Music.hidden ? "Playing" : (Music.spoken.chapterTitle || root.track?.title || "Unknown title")
        }
        Label {
            visible: root.spoken && !Music.hidden
            width: Math.min(implicitWidth, parent.width)
            role: "body"
            color: Theme.primary
            elide: Text.ElideRight
            text: Music.spoken.book ? (Music.spoken.chapter ? root.track?.title + " · " : "") + (root.track?.artist ?? "") : (root.track?.artist ?? "")

            MouseArea {
                anchors.fill: parent
                enabled: root.app !== null
                cursorShape: Qt.PointingHandCursor
                onClicked: root.app.router.openItem(Music.spoken.book ? {
                    kind: "book",
                    id: root.track.id,
                    title: root.track.title
                } : {
                    kind: "show",
                    id: root.showId,
                    title: root.track.artist
                })
            }
        }
        Row {
            width: parent.width
            visible: !Music.hidden && !root.spoken

            Label {
                id: artistLink
                role: "body"
                color: Theme.primary
                elide: Text.ElideRight
                width: Math.min(implicitWidth, parent.width / 2)
                text: root.track?.artist ?? ""

                MouseArea {
                    anchors.fill: parent
                    enabled: root.app !== null && (root.track?.artist_id ?? "") !== ""
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.app.router.openArtist(root.track.artist_id)
                }
            }
            Label {
                role: "body"
                color: Theme.primary
                elide: Text.ElideRight
                width: parent.width - artistLink.width
                text: root.track?.album ? " · " + root.track.album : ""

                MouseArea {
                    anchors.fill: parent
                    enabled: root.app !== null && (root.track?.album_id ?? "") !== ""
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.app.router.openAlbum(root.track.album_id)
                }
            }
        }
        Label {
            width: parent.width
            visible: Music.playerError !== ""
            role: "bodySmall"
            color: Theme.error
            elide: Text.ElideRight
            text: Music.playerErrorText
        }
    }
    IconButton {
        id: starButton
        visible: root.star && !root.spoken
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        kind: "plain"
        icon: "star"
        iconFilled: root.starred
        contentColor: root.starred ? Theme.yellow : Theme.onSurfaceVariant
        accessibleName: root.starred ? "Unstar" : "Star"
        enabled: root.track !== null && !Music.hidden
        onClicked: Music.star(root.track.id, !root.starred, "track")
    }
}
