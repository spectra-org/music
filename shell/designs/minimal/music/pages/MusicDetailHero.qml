import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The hero of an album, playlist, artist or genre page: the
// cover (round for an artist), kind and year, the name, the artist as a
// link (album) or the owner (playlist), counts and length, then Play,
// Shuffle, star, add to the queue and an instant mix. Scrolls with
// the page's list.
//   page: the MusicDetailPage (kind, itemId, head, reply, items, metaLine,
//         playAll(shuffled), artistRequested(id))
Item {
    id: root

    property var page: null

    width: page?.width ?? 0
    height: hero.height + Look.space.lg

    Row {
        id: hero
        width: parent.width
        height: Math.max(MusicLook.hero, info.implicitHeight)
        spacing: Look.space.lg

        MusicCover {
            anchors.verticalCenter: parent.verticalCenter
            width: MusicLook.hero
            height: MusicLook.hero
            item: root.page.head ?? {
                kind: root.page.kind
            }
            dpr: root.page.dpr
            radius: root.page.kind === "artist" ? width / 2 : Look.radiusNormal
        }

        Column {
            id: info
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - MusicLook.hero - parent.spacing
            spacing: Look.space.xs

            Label {
                role: "label"
                color: Theme.onSurfaceVariant
                text: (({
                            album: "ALBUM",
                            playlist: "PLAYLIST",
                            artist: "ARTIST",
                            genre: "GENRE"
                        })[root.page.kind] ?? "") + (root.page.kind === "album" && root.page.head?.year ? " · " + root.page.head.year : "")
            }
            Label {
                width: parent.width
                role: "headline"
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
                text: root.page.head?.name ?? root.page.reply?.title ?? ""
            }
            Label {
                visible: text !== ""
                width: Math.min(implicitWidth, parent.width)
                role: "body"
                color: root.page.kind === "album" ? Theme.primary : Theme.onSurfaceVariant
                elide: Text.ElideRight
                text: root.page.kind === "album" ? (root.page.head?.artist ?? "") : root.page.kind === "playlist" ? (root.page.head?.owner ? "by " + root.page.head.owner : "") : ""

                MouseArea {
                    anchors.fill: parent
                    enabled: root.page.kind === "album" && (root.page.head?.artist_id ?? "") !== ""
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.page.artistRequested(root.page.head.artist_id)
                }
            }
            Label {
                visible: text !== ""
                width: parent.width
                role: "bodySmall"
                color: Theme.onSurfaceVariant
                elide: Text.ElideRight
                text: root.page.metaLine
            }
            Item {
                width: 1
                height: Look.space.xs
            }
            Flow {
                visible: root.page.kind !== "genre"
                width: parent.width
                spacing: Look.space.sm

                Button {
                    text: "Play"
                    icon: "play_arrow"
                    enabled: root.page.items.length > 0
                    onClicked: root.page.playAll(false)
                }
                Button {
                    kind: "tonal"
                    text: "Shuffle"
                    icon: "shuffle"
                    enabled: root.page.items.length > 0
                    onClicked: root.page.playAll(true)
                }
                IconButton {
                    visible: ["album", "artist"].includes(root.page.kind) && root.page.head !== null
                    icon: "star"
                    iconFilled: root.page.starred
                    contentColor: root.page.starred ? Theme.yellow : Theme.onSecondaryContainer
                    accessibleName: root.page.starred ? "Unstar" : "Star"
                    onClicked: Music.star(root.page.itemId, !root.page.starred, root.page.kind)
                }
                IconButton {
                    icon: "playlist_add"
                    accessibleName: "Add to queue"
                    enabled: root.page.items.length > 0
                    onClicked: Music.queueAddWhole(root.page.kind, root.page.itemId, false)
                }
                IconButton {
                    icon: "radio"
                    accessibleName: "Instant mix"
                    enabled: root.page.items.length > 0
                    onClicked: Music.mix(root.page.kind, root.page.itemId)
                }
            }
        }
    }
}
