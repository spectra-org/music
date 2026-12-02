pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The playlist-hero section (Home, "From your playlists"): a card with
// the playlist's cover, name, songs and length and a play button (a click
// opens it), beside its first tracks (numbered; a click plays the
// playlist from there). Set the width.
//   head: the playlist, items: its tracks, size, dpr
//   app: the MusicApp (open, menu)
Item {
    id: root

    property var head: null
    property var items: []
    property string size: "m"
    property var app: null
    property real dpr: 1

    readonly property int cover: Math.round(MusicLook.heroCard * ({
            s: 0.75,
            m: 1,
            l: 1.25
        })[size]) - 2 * Look.space.md
    readonly property string currentId: Music.track?.id ?? ""

    implicitHeight: Math.max(card.height, list.implicitHeight)

    Surface {
        id: card
        width: root.cover + 2 * Look.space.md
        height: root.cover + 2 * Look.space.md + names.implicitHeight + Look.space.sm
        radius: Look.radiusNormal
        level: "high"
        bordered: false

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: root.app?.router.openItem(root.head)
        }
        MusicCover {
            id: art
            x: Look.space.md
            y: Look.space.md
            width: root.cover
            height: root.cover
            item: root.head ?? {
                kind: "playlist"
            }
            dpr: root.dpr
            radius: Look.radiusSmall
        }
        IconButton {
            x: art.x + art.width - width - Look.space.sm
            y: art.y + art.height - height - Look.space.sm
            kind: "filled"
            icon: "play_arrow"
            accessibleName: "Play"
            enabled: root.head !== null
            onClicked: Music.playPlaylist(root.head.id, false)
        }
        Column {
            id: names
            x: Look.space.md
            anchors.top: art.bottom
            anchors.topMargin: Look.space.sm
            width: root.cover

            Label {
                width: parent.width
                role: "bodyStrong"
                elide: Text.ElideRight
                text: root.head?.name ?? ""
            }
            Label {
                width: parent.width
                role: "bodySmall"
                color: Theme.onSurfaceVariant
                elide: Text.ElideRight
                text: [root.head?.songs !== undefined ? root.head.songs + " songs" : "", root.head?.duration ? Music.fmtLong(root.head.duration) : ""].filter(s => s !== "").join(" · ")
            }
        }
    }

    Column {
        id: list
        anchors.left: card.right
        anchors.leftMargin: Look.space.lg
        anchors.right: parent.right
        spacing: Look.space.xs / 2

        Repeater {
            model: root.items

            MusicTrackRow {
                required property var modelData
                required property int index
                width: list.width
                track: modelData
                number: index + 1
                showArtist: true
                current: Music.sameId(modelData.id, root.currentId)
                dpr: root.dpr
                onActivated: Music.playFrom(root.items.map(t => t.id), index, root.head ? {
                    kind: "playlist",
                    id: root.head.id
                } : null)
                onPlayNextRequested: Music.queueAdd([modelData.id], true)
                onQueueRequested: Music.queueAdd([modelData.id], false)
                onMenuRequested: anchor => root.app?.showMenu(modelData, anchor)
            }
        }
    }
}
