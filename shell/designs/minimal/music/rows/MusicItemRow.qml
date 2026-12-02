import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A row for an artist, album, playlist or genre in the music library
// (Artists, Playlists, search results): thumbnail (round for an artist),
// the name, a line under it (album count; artist and year; songs, length
// and owner), a chevron. Enter or a click opens it; Up/Down move.
//   item: the artist, album or playlist
//   dpr:  device pixel ratio
//   showArtist: an album's artist before its year (false on its artist's
//         page: the year alone)
//   opened()
ListRow {
    id: row

    property var item: null
    property real dpr: 1
    property bool showArtist: true

    signal opened

    readonly property string sub: {
        const it = item;
        if (!it)
            return "";
        if (it.kind === "artist")
            return it.albums === undefined ? "" : it.albums + (it.albums === 1 ? " album" : " albums");
        if (it.kind === "album")
            return [row.showArtist ? (it.artist ?? "") : "", it.year ? String(it.year) : ""].filter(s => s !== "").join(" · ");
        if (it.kind === "genre")
            return [it.albums !== undefined ? it.albums + (it.albums === 1 ? " album" : " albums") : "", it.songs !== undefined ? it.songs + (it.songs === 1 ? " song" : " songs") : ""].filter(s => s !== "").join(" · ");
        if (it.kind === "playlist")
            return [it.songs !== undefined ? it.songs + (it.songs === 1 ? " song" : " songs") : "", it.duration ? Music.fmtLong(it.duration) : "", it.owner ?? ""].filter(s => s !== "").join(" · ");
        return "";
    }

    height: Look.control.lg + Look.space.sm
    radius: Look.radiusNormal
    activeFocusOnTab: true
    Accessible.name: item?.name ?? ""
    onClicked: row.opened()

    Keys.onPressed: e => {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter)
            row.opened();
        else if (e.key === Qt.Key_Down || e.key === Qt.Key_Up) {
            const n = row.nextItemInFocusChain(e.key === Qt.Key_Down);
            if (n)
                n.forceActiveFocus();
        } else
            return;
        e.accepted = true;
    }

    SelectionRing {
        radius: row.radius
        shown: row.activeFocus
    }

    MusicCover {
        id: thumb
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        width: MusicLook.thumb
        height: MusicLook.thumb
        item: row.item
        dpr: row.dpr
        radius: row.item?.kind === "artist" ? width / 2 : Look.radiusSmall
    }
    Column {
        anchors.left: thumb.right
        anchors.leftMargin: Look.space.md
        anchors.right: chevron.left
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter

        Label {
            width: parent.width
            role: "bodyStrong"
            color: row.fg
            elide: Text.ElideRight
            text: row.item?.name ?? ""
        }
        Label {
            visible: text !== ""
            width: parent.width
            role: "bodySmall"
            color: row.fgVariant
            elide: Text.ElideRight
            text: row.sub
        }
    }
    Icon {
        id: chevron
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        name: "chevron_right"
        size: Look.icon.md
        color: row.fgVariant
    }
}
