pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/music.js" as Words
import "../../../../modules/music/discs.js" as Discs

// An album, playlist, artist or genre page: back and where it came from
// with the page's filter field (local and instant: tracks by title,
// artist, album; albums by name (a genre's also by artist); Ctrl+F focuses
// it, Esc clears it, then leaves), the hero, then the tracks (album,
// playlist; Enter plays the shown ones from there; an album with two or
// more discs by disc: a header per disc or "1-01" numbers with a divider,
// `discs` in the layout), the albums by release type (artist, in the
// Albums page's look) or the albums (genre). The hero scrolls with the
// list.
//   app:   the MusicApp (the Albums page's look)
//   kind:  "album" | "playlist" | "artist" | "genre" (its albums)
//   itemId: the item's id
//   crumb: the back line ("Albums · Newest")
//   dpr:   device pixel ratio
//   backRequested(), artistRequested(id), opened(item), played(item),
//   menuRequested(track, anchor)
Item {
    id: root

    property var app: null
    property string kind: "album"
    property string itemId: ""
    property string crumb: ""
    property real dpr: 1
    property alias filter: filterField.text

    signal backRequested
    signal artistRequested(string id)
    signal opened(var item)
    signal played(var item)
    signal menuRequested(var track, Item anchor)

    // A genre is its albums (`albums` by `genre`), with a made-up head.
    readonly property string listKind: kind === "genre" ? "albums" : kind
    readonly property var listArgs: kind === "genre" ? {
        genre: itemId,
        sort: "alpha",
        offset: 0,
        size: 500
    } : {
        id: itemId
    }
    // Shown: the kept reply at once, then a changed answer (an equal one is
    // the same object and skipped, so nothing re-renders or scrolls).
    property var reply: null
    property string error: ""
    readonly property var head: kind === "genre" ? {
        kind: "genre",
        id: itemId,
        name: itemId
    } : reply?.head ?? null
    readonly property var items: reply?.items ?? []
    readonly property bool albums: kind === "artist" || kind === "genre"
    readonly property var shown: Words.filterItems(items, filter, albums ? (kind === "genre" ? ["name", "artist"] : ["name"]) : ["title", "artist", "album"])
    readonly property var trackIds: albums ? [] : shown.map(t => t.id)
    readonly property var groups: kind === "artist" ? Words.releaseGroups(shown, itemId) : []
    readonly property var albumOpts: MusicLayout.pageOptsOf(app?.layout ?? null, "albums")
    readonly property real length: head?.duration ?? items.reduce((s, t) => s + (t.duration ?? 0), 0)
    readonly property bool starred: Music.isStarred(head)
    readonly property string currentId: Music.track?.id ?? ""
    // Discs only on albums that have two or more.
    readonly property int discCount: kind === "album" ? Discs.count(items) : 1
    readonly property bool compactDiscs: discCount > 1 && (app?.layout?.discs ?? "headers") === "compact"

    // Plays one disc of the album (the shown tracks on it).
    function playDisc(disc: int): void {
        Music.playFrom(Discs.tracksOn(shown, disc).map(t => t.id), 0, {
            kind: kind,
            id: itemId
        });
    }

    function load(): void {
        const k = listKind;
        const a = JSON.stringify(listArgs);
        Music.list(listKind, listArgs, r => {
            if (!root || k !== root.listKind || a !== JSON.stringify(root.listArgs))
                return;
            root.error = r.ok ? "" : (r.error ?? "server");
            if (r.ok && r !== root.reply)
                root.reply = r;
        });
    }
    function playAll(shuffled: bool): void {
        if (kind === "album")
            Music.playAlbum(itemId, shuffled);
        else if (kind === "playlist")
            Music.playPlaylist(itemId, shuffled);
        else if (kind === "artist")
            Music.playArtist(itemId, shuffled);
    }
    function focusFirst(): void {
        if (kind === "genre")
            grid.forceActiveFocus();
        else if (kind === "artist")
            artistFlick.forceActiveFocus();
        else
            tracks.itemAtIndex(0)?.forceActiveFocus();
    }
    // Ctrl+F on this page.
    function focusFilter(): void {
        filterField.forceActiveFocus();
        filterField.input.selectAll();
    }
    function reload(): void {
        const c = Music.cached(listKind, listArgs);
        if (c !== reply)
            reply = c;
        error = "";
        if (!Music.fresh(listKind, listArgs))
            Qt.callLater(load);
    }
    onItemIdChanged: {
        filter = "";
        reload();
    }
    onKindChanged: {
        filter = "";
        reload();
    }
    // Kept from this library sync: shown as is; a new sync or
    // connection asks again.
    Component.onCompleted: reload()
    Connections {
        target: Music
        function onLibraryRevChanged() {
            root.load();
        }
        function onEpochChanged() {
            root.load();
        }
    }

    readonly property string metaLine: {
        const h = head;
        if (!h)
            return "";
        const parts = [];
        if (discCount > 1)
            parts.push(discCount + " discs");
        if (albums)
            parts.push(items.length + (items.length === 1 ? " album" : " albums"));
        else {
            const n = h.songs ?? items.length;
            parts.push(n + (n === 1 ? " track" : " tracks"));
            if (length > 0)
                parts.push(Music.fmtLong(length));
        }
        if (kind === "album" && h.play_count > 0)
            parts.push("played " + h.play_count + (h.play_count === 1 ? " time" : " times"));
        return parts.join(" · ");
    }

    // Back and where it came from; the filter at the end.
    MusicBackRow {
        id: backRow
        crumb: root.crumb
        crumbRight: filterField.width + Look.space.md
        onBack: root.backRequested()

        Field {
            id: filterField
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(Look.fieldWidth, parent.width / 2)
            icon: "filter_list"
            placeholder: "Filter " + (({
                        album: "this album",
                        playlist: "this playlist",
                        artist: "albums",
                        genre: "albums"
                    })[root.kind] ?? "")
            hint: text.trim() !== "" ? String(root.shown.length) : ""
            onKeyPressed: e => {
                if (e.key === Qt.Key_Escape && text !== "") {
                    text = "";
                    e.accepted = true;
                } else if (e.key === Qt.Key_Down) {
                    root.focusFirst();
                    e.accepted = true;
                }
            }
        }
    }

    Component {
        id: heroComponent
        MusicDetailHero {
            page: root
        }
    }

    // Album, playlist: the tracks.
    ListView {
        id: tracks
        visible: !root.albums
        anchors.top: backRow.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        spacing: Look.space.xs / 2
        boundsBehavior: Flickable.StopAtBounds
        keyNavigationEnabled: false
        header: heroComponent
        model: !root.albums ? root.shown : []

        WheelScroll {
            view: tracks
        }

        delegate: Column {
            id: entry

            required property var modelData
            required property int index
            readonly property bool discStart: root.discCount > 1 && Discs.starts(root.shown, index)
            readonly property int disc: Discs.discOf(modelData)

            width: tracks.width
            // The list focuses entries; the row takes it.
            onActiveFocusChanged: if (activeFocus)
                trackRow.forceActiveFocus()

            // Room between discs.
            Item {
                visible: entry.discStart && entry.index > 0
                width: 1
                height: root.compactDiscs ? Look.space.xs : Look.space.md
            }
            Rectangle {
                visible: entry.discStart && entry.index > 0 && root.compactDiscs
                x: Look.space.sm
                width: parent.width - 2 * Look.space.sm
                height: 1
                color: Theme.outlineVariant
            }
            Item {
                visible: entry.discStart && entry.index > 0 && root.compactDiscs
                width: 1
                height: Look.space.xs
            }
            MusicDiscHeader {
                visible: entry.discStart && !root.compactDiscs
                width: parent.width
                disc: entry.disc
                title: Discs.title(root.head, entry.disc)
                readonly property var onDisc: visible ? Discs.tracksOn(root.shown, entry.disc) : []
                tracks: onDisc.length
                length: onDisc.reduce((s, t) => s + (t.duration ?? 0), 0)
                onPlayed: root.playDisc(entry.disc)
            }
            MusicTrackRow {
                id: trackRow

                width: parent.width
                track: entry.modelData
                number: root.kind === "album" ? (entry.modelData.track || entry.index + 1) : root.items.indexOf(entry.modelData) + 1
                numberText: root.discCount > 1 ? Discs.number(root.shown, entry.index, root.compactDiscs) : ""
                numberWidth: root.compactDiscs ? Look.control.md : Look.control.sm
                showArtist: root.kind === "playlist"
                current: Music.sameId(entry.modelData.id, root.currentId)
                dpr: root.dpr
                onActivated: Music.playFrom(root.trackIds, entry.index, {
                    kind: root.kind,
                    id: root.itemId
                })
                onPlayNextRequested: Music.queueAdd([entry.modelData.id], true)
                onQueueRequested: Music.queueAdd([entry.modelData.id], false)
                onMenuRequested: anchor => root.menuRequested(entry.modelData, anchor)
                onActiveFocusChanged: if (activeFocus)
                    tracks.positionViewAtIndex(entry.index, ListView.Contain)
            }
        }
    }

    // Artist: its albums by release type.
    Flickable {
        id: artistFlick
        visible: root.kind === "artist"
        anchors.top: backRow.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: artistCol.implicitHeight + Look.space.lg

        WheelScroll {
            view: artistFlick
        }

        Column {
            id: artistCol
            width: artistFlick.width

            MusicDetailHero {
                page: root
            }
            MusicArtistReleases {
                width: parent.width
                groups: root.groups
                look: root.albumOpts.look === "list" ? "list" : "grid"
                size: root.albumOpts.size ?? "m"
                fields: root.albumOpts.fields ?? null
                dpr: root.dpr
                onOpened: item => root.opened(item)
                onPlayed: item => root.played(item)
            }
        }
    }

    // Genre: its albums.
    MusicGrid {
        id: grid
        visible: root.kind === "genre"
        anchors.top: backRow.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        header: heroComponent
        items: root.kind === "genre" ? root.shown : []
        dpr: root.dpr
        onOpened: item => root.opened(item)
        onPlayed: item => root.played(item)
    }

    Label {
        anchors.top: backRow.bottom
        anchors.topMargin: MusicLook.hero + Look.space.xxl * 2
        anchors.horizontalCenter: parent.horizontalCenter
        visible: root.filter.trim() !== "" && root.items.length > 0 && root.shown.length === 0
        role: "body"
        color: Theme.onSurfaceVariant
        text: "Nothing here matches “" + root.filter.trim() + "”"
    }

    MusicStatus {
        anchors.fill: parent
        visible: root.reply === null && root.error !== ""
        status: "error"
        error: root.error
    }
}
