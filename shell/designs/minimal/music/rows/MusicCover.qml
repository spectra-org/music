import QtQuick
import Quickshell.Widgets
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// A cover in the music library: the cached file the daemon handed over
// (Music.coverOf: the item's own, or one pushed later), else a quiet
// placeholder with the item's glyph (also while hidden). A book, a series,
// a show or an episode (or their queue entries) without art gets
// MusicArtTint; a book's cover is fitted on surfaceContainerHigh, never
// cropped (portrait covers). Set width and height.
//   item:   an album, artist, playlist or track (or null: the placeholder)
//   radius: corners (an artist's is round: pass width / 2)
//   dpr:    device pixel ratio, for the decode size
Item {
    id: root

    property var item: null
    property real radius: Look.radiusSmall
    property real dpr: 1

    readonly property string path: Music.coverOf(item)
    readonly property string glyph: ({
            artist: "person",
            playlist: "queue_music",
            track: "music_note",
            genre: "category",
            author: "history_edu",
            series: "collections_bookmark",
            collection: "collections"
        })[item?.kind] ?? "album"
    readonly property bool spoken: S.artGlyph(item) !== ""
    readonly property bool fit: item?.kind === "book" || (item?.kind === "track" && item?.media === "audiobook")

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: Theme.surfaceContainerHighest
        visible: !art.visible && !root.spoken

        Icon {
            anchors.centerIn: parent
            name: root.glyph
            size: root.width >= MusicLook.shelfCover.m ? Look.icon.xl : root.width >= Look.control.lg ? Look.icon.lg : Look.icon.md
            filled: true
            color: Theme.onSurfaceVariant
        }
    }
    MusicArtTint {
        anchors.fill: parent
        visible: !art.visible && root.spoken
        item: root.item
        radius: root.radius
    }

    ClippingRectangle {
        id: art
        anchors.fill: parent
        radius: root.radius
        color: root.fit ? Look.surfaceColor("high") : "transparent"
        visible: img.status === Image.Ready

        Image {
            id: img
            anchors.fill: parent
            asynchronous: true
            cache: true
            fillMode: root.fit ? Image.PreserveAspectFit : Image.PreserveAspectCrop
            sourceSize: Qt.size(Math.ceil(root.width * root.dpr), Math.ceil(root.height * root.dpr))
            source: root.path !== "" ? "file://" + root.path : ""
        }
    }
}
