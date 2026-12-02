import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/music.js" as Words
import "../../../../modules/music/spoken.js" as S

// A cover tile in the music library (shelves, grids,
// an artist's albums): the cover, the name, the artist (or a count). Hover
// shows a play button on the cover (albums, playlists). Keyboard: the view
// that holds it moves the selection, Enter opens. The selection shows only
// while the keyboard is in use (Music.keyNav; a mouse move or a scroll ends
// it) and stays inside the cover (a tint, an inner ring and the play
// button as on hover): nothing draws outside the tile, so a clipping
// shelf never cuts it. Resting on it 300 ms asks for its page ahead.
//   item:     an album, artist, playlist, genre or track; a book, a show
//             or an episode (a progress bar on the cover and
//             the time left in the accent under the line; a show's new
//             episodes as a tag on the cover)
//   size:     the cover's edge (the tile is that wide)
//   fields:   what the line under the name shows (null: by kind; album:
//             artist, year; artist: albums; playlist: songs, owner; genre:
//             albums, songs)
//   selected: the view's current tile (shown while Music.keyNav)
//   dpr:      device pixel ratio
//   opened(), played(), menuRequested(anchor) (a book or an episode: a
//             right-click)
Item {
    id: root

    property var item: null
    property int size: MusicLook.shelfCover.m
    property var fields: null
    property bool selected: false
    property real dpr: 1

    signal opened
    signal played
    signal menuRequested(Item anchor)

    readonly property bool marked: selected && Music.keyNav
    readonly property bool round: item?.kind === "artist"
    readonly property string sub: {
        const it = item;
        if (!it)
            return "";
        if (it.kind === "book")
            return S.bookSub(it);
        if (it.kind === "show")
            return it.author ?? Words.count(it.episodes, "episode");
        if (it.kind === "episode")
            return it.show ?? "";
        const f = fields ?? ({
                album: ["artist", "year"],
                artist: ["albums"],
                playlist: ["songs"],
                genre: ["albums"],
                track: ["artist"]
            })[it.kind] ?? [];
        const parts = [];
        for (const k of f) {
            if (k === "artist")
                parts.push(it.artist ?? "");
            else if (k === "year")
                parts.push(it.year ? String(it.year) : "");
            else if (k === "albums")
                parts.push(Words.count(it.albums, "album"));
            else if (k === "songs")
                parts.push(Words.count(it.songs, "song"));
            else if (k === "owner")
                parts.push(it.owner ?? "");
        }
        return parts.filter(p => p !== "").join(" · ");
    }

    width: size
    readonly property bool spoken: ["book", "episode"].includes(item?.kind ?? "")
    // A book or an episode: where it is; a show: its latest episode's date.
    readonly property string progressText: item?.kind === "show" ? S.day(item?.latest ?? 0) : ""
    readonly property bool started: spoken && S.state(item?.progress ?? null) === "in_progress"
    // A finished book or episode: a check on the cover, the tile dimmed.
    readonly property bool done: spoken && S.state(item?.progress ?? null) === "played"

    height: size + Look.space.sm + name.implicitHeight + (subLabel.visible ? Look.space.xs / 2 + subLabel.implicitHeight : 0) + (progressLabel.visible ? Look.space.xs / 2 + progressLabel.implicitHeight : 0) + (stateLine.visible ? Look.space.xs / 2 + stateLine.implicitHeight : 0)

    Accessible.role: Accessible.Button
    Accessible.name: item?.name ?? ""
    Accessible.onPressAction: root.opened()

    MusicCover {
        id: cover
        width: root.size
        height: root.size
        item: root.item
        dpr: root.dpr
        radius: root.round ? root.size / 2 : Look.radiusNormal

        Rectangle {
            anchors.fill: parent
            radius: cover.radius
            color: Theme.onSurface
            opacity: root.marked ? Look.stateLayer.press : mouse.containsMouse ? Look.stateLayer.hover : 0
            Behavior on opacity {
                SmallAnim {}
            }
        }

        // Inside the cover, so no clip can cut it.
        SelectionRing {
            radius: cover.radius
            shown: root.marked
        }
        // Finished, dimmed with a check.
        Rectangle {
            anchors.fill: parent
            visible: root.done
            radius: cover.radius
            color: Theme.surfaceContainer
            opacity: MusicLook.stackDim
        }
        Rectangle {
            visible: root.done
            x: cover.width - width - Look.space.sm
            y: Look.space.sm
            width: MusicLook.badge
            height: width
            radius: width / 2
            color: Theme.green

            Icon {
                anchors.centerIn: parent
                name: "check"
                size: Look.icon.md
                color: Theme.onPrimary
            }
        }
        // A show's new episodes.
        Rectangle {
            visible: root.item?.kind === "show" && (root.item?.new_episodes ?? 0) > 0
            x: Look.space.sm
            y: Look.space.sm
            width: newTag.implicitWidth + 2 * Look.space.sm
            height: newTag.implicitHeight + Look.space.xs
            radius: Look.radiusFull
            color: Theme.primary

            Label {
                id: newTag
                anchors.centerIn: parent
                role: "caption"
                color: Theme.onPrimary
                // The unplayed count alone.
                text: (root.item?.new_episodes ?? 0) > 99 ? "99+" : String(root.item?.new_episodes ?? 0)
            }
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onPositionChanged: Music.keyNav = false
        acceptedButtons: root.spoken ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton
        onClicked: e => e.button === Qt.RightButton ? root.menuRequested(cover) : root.opened()
    }
    // Resting on an album, playlist or artist for a moment asks for its page
    // (kept, so opening it shows at once).
    Timer {
        running: mouse.containsMouse && ["album", "playlist", "artist"].includes(root.item?.kind ?? "")
        interval: 300
        onTriggered: Music.prefetch(root.item.kind, {
            id: root.item.id
        })
    }

    IconButton {
        x: cover.width - width - Look.space.sm
        y: cover.height - height - Look.space.sm
        visible: !root.round && root.item?.kind !== "genre" && root.item?.kind !== "show" && (mouse.containsMouse || hovered || root.marked)
        size: "sm"
        kind: "filled"
        icon: "play_arrow"
        accessibleName: "Play"
        activeFocusOnTab: false
        onClicked: root.played()
    }

    Label {
        id: name
        y: root.size + Look.space.sm
        width: root.width
        horizontalAlignment: root.round ? Text.AlignHCenter : Text.AlignLeft
        role: "bodyStrong"
        color: root.done ? Theme.onSurfaceVariant : Theme.onSurface
        elide: Text.ElideRight
        text: Music.hidden && root.item?.kind === "track" ? "Hidden" : (root.item?.name ?? root.item?.title ?? "")
    }
    Label {
        id: subLabel
        visible: text !== ""
        anchors.top: name.bottom
        anchors.topMargin: Look.space.xs / 2
        width: root.width
        horizontalAlignment: root.round ? Text.AlignHCenter : Text.AlignLeft
        role: "bodySmall"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: root.sub
    }
    Label {
        id: progressLabel
        visible: text !== ""
        anchors.top: subLabel.visible ? subLabel.bottom : name.bottom
        anchors.topMargin: Look.space.xs / 2
        width: root.width
        role: "bodySmall"
        color: root.started ? Theme.primary : Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: root.progressText
    }
    MusicTileState {
        id: stateLine
        visible: root.spoken && line.text !== ""
        anchors.top: subLabel.visible ? subLabel.bottom : name.bottom
        anchors.topMargin: Look.space.xs / 2
        width: root.width
        item: root.spoken ? root.item : null
    }
}
