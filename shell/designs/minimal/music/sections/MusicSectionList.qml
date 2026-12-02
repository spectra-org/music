pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A list section (Home): tracks as rows with their cover (a click
// plays the list from there), or albums, artists, playlists as item rows
// (a click opens). Two columns from a wide content on (rows fill down
// the first column, then the second). Set the width.
//   items, dpr
//   app: the MusicApp (the track menu)
//   opened(item)
Row {
    id: root

    property var items: []
    property var app: null
    property real dpr: 1

    signal opened(var item)

    readonly property bool tracks: items.length > 0 && items[0].kind === "track"
    // Podcast episodes: their own rows.
    readonly property bool episodes: items.length > 0 && items[0].kind === "episode"
    readonly property int cols: width >= MusicLook.narrow - MusicLook.sidebar ? 2 : 1
    readonly property int perCol: Math.ceil(items.length / cols)
    readonly property real colWidth: (width - (cols - 1) * spacing) / cols
    readonly property string currentId: Music.track?.id ?? ""

    spacing: Look.space.lg

    Repeater {
        model: root.cols

        Column {
            id: column
            required property int index
            readonly property int first: index * root.perCol
            width: root.colWidth
            spacing: Look.space.xs / 2

            Repeater {
                model: root.episodes ? root.items.slice(column.first, column.first + root.perCol) : []

                MusicEpisodeRow {
                    required property var modelData
                    width: column.width
                    episode: modelData
                    thumb: true
                    details: false
                    dpr: root.dpr
                    onMenuRequested: anchor => root.app?.showSpokenMenu(modelData, anchor, "continue")
                }
            }
            Repeater {
                model: root.tracks ? root.items.slice(column.first, column.first + root.perCol) : []

                MusicTrackRow {
                    required property var modelData
                    required property int index
                    width: column.width
                    track: modelData
                    thumb: true
                    showArtist: true
                    current: Music.sameId(modelData.id, root.currentId)
                    dpr: root.dpr
                    onActivated: Music.play(root.items.map(t => t.id), column.first + index)
                    onPlayNextRequested: Music.queueAdd([modelData.id], true)
                    onQueueRequested: Music.queueAdd([modelData.id], false)
                    onMenuRequested: anchor => root.app?.showMenu(modelData, anchor)
                }
            }
            Repeater {
                model: root.tracks || root.episodes ? [] : root.items.slice(column.first, column.first + root.perCol)

                MusicItemRow {
                    required property var modelData
                    width: column.width
                    item: modelData
                    dpr: root.dpr
                    onOpened: root.opened(modelData)
                }
            }
        }
    }
}
