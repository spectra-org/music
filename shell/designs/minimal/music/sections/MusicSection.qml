import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// One Home section: the head line and its items in the section's
// look: shelf, grid, list or playlist-hero (a playlist only). Tracks play
// from where they are clicked; albums, artists, playlists open. Editing
// (in place): a dashed frame round it (solid primary while its options are open), the
// head's edit controls; the steps change the layout at once. Set the width.
//   app: the MusicApp; section: the section; editing
//   handleArea: (read) the head's handle (Home drags)
Item {
    id: root

    property var app: null
    property var section: null
    property bool editing: false
    property real dpr: 1
    readonly property alias handleArea: head.handleArea
    readonly property bool optionsOpen: app?.optionsFor === section?.id

    readonly property bool tracks: MusicLayout.trackKinds.includes(section?.kind ?? "")
    readonly property string look: section?.look === "playlist-hero" && section?.kind !== "playlist" ? "list" : (section?.look ?? "shelf")
    readonly property int pad: editing ? Look.space.md : 0
    // Continue listening: only with an account serving the
    // kind; outside edit mode only when something is in it.
    readonly property string spokenMedia: section?.kind === "continue_books" ? "audiobook" : section?.kind === "continue_episodes" ? "podcast" : ""

    visible: spokenMedia === "" || (Music.serves(spokenMedia) && (editing || feed.items.length > 0))

    implicitHeight: body.y + body.height + pad

    function patch(p: var): void {
        app.changeLayout(l => MusicLayout.patchSection(l, section.id, p));
    }
    function step(list: var, value: var): var {
        return list[(list.indexOf(value) + 1) % list.length];
    }
    function open(item: var): void {
        if (item?.kind === "track")
            Music.playFrom(feed.items.map(t => t.id), feed.items.indexOf(item), section.kind === "playlist" ? {
                kind: "playlist",
                id: section.source
            } : null);
        else
            app.router.openItem(item);
    }

    MusicSectionFeed {
        id: feed
        section: root.section
    }

    DashedFrame {
        visible: root.editing && !root.optionsOpen
        anchors.fill: parent
        line: Look.stroke.hairline * 1.5
    }
    Rectangle {
        visible: root.editing && root.optionsOpen
        anchors.fill: parent
        radius: Look.radiusNormal
        color: "transparent"
        border.width: Look.stroke.ring
        border.color: Theme.primary
    }

    MusicSectionHead {
        id: head
        x: root.pad
        y: root.pad
        width: parent.width - 2 * root.pad
        section: root.section
        editing: root.editing
        optionsOpen: root.optionsOpen
        onAllClicked: {
            const a = feed.all;
            if (["playlist", "genre"].includes(a.view))
                root.app.router.go(Object.assign({
                    crumb: "Home"
                }, a));
            else
                root.app.router.tab(a.view, a.sort ? {
                    sort: a.sort
                } : null);
        }
        onLookStepped: root.patch({
            look: root.step(root.section.kind === "playlist" ? ["playlist-hero", "list", "shelf", "grid"] : root.tracks ? ["list", "shelf", "grid"] : ["shelf", "grid", "list"], root.section.look)
        })
        onSizeStepped: root.patch({
            size: root.step(["s", "m", "l"], root.section.size)
        })
        onCountStepped: {
            if (["shelf", "grid"].includes(root.look))
                root.patch({
                    rows: root.step([1, 2, 3], root.section.rows)
                });
            else
                root.patch({
                    count: root.step([3, 5, 6, 10], root.section.count)
                });
        }
        onOptionsClicked: anchor => root.app.showOptions(root.section.id, anchor)
        onRemoveClicked: root.app.changeLayout(l => MusicLayout.removeSection(l, root.section.id))
    }

    Item {
        id: body
        x: root.pad
        y: head.y + head.height + Look.space.sm
        width: parent.width - 2 * root.pad
        height: Math.max(note.visible ? note.implicitHeight + Look.space.sm : 0, shelf.visible ? shelf.height - Look.space.md : grid.visible ? grid.height : list.visible ? list.height : hero.visible ? hero.implicitHeight : 0)

        Label {
            id: note
            visible: feed.items.length === 0 && !feed.loading
            role: "body"
            color: Theme.onSurfaceVariant
            text: ["playlist", "genre"].includes(root.section?.kind) && (root.section?.source ?? "") === "" ? "Pick a " + root.section.kind + " in the section's options" : feed.error !== "" ? Music.errorText(feed.error) : "Nothing here yet"
        }
        MusicSectionShelf {
            id: shelf
            visible: root.look === "shelf" && feed.items.length > 0
            width: parent.width
            items: feed.items
            size: root.section?.size ?? "m"
            rows: root.section?.rows ?? 1
            dpr: root.dpr
            onOpened: item => root.open(item)
            onPlayed: item => root.app.router.playItem(item)
            onMenuRequested: (item, anchor) => root.app?.showSpokenMenu(item, anchor, root.spokenMedia !== "" ? "continue" : "")
        }
        MusicSectionGrid {
            id: grid
            visible: root.look === "grid" && feed.items.length > 0
            width: parent.width
            items: feed.items
            size: root.section?.size ?? "m"
            rows: root.section?.rows ?? 1
            dpr: root.dpr
            onOpened: item => root.open(item)
            onPlayed: item => root.app.router.playItem(item)
            onMenuRequested: (item, anchor) => root.app?.showSpokenMenu(item, anchor, root.spokenMedia !== "" ? "continue" : "")
        }
        MusicSectionList {
            id: list
            visible: root.look === "list" && feed.items.length > 0
            width: parent.width
            items: feed.items
            app: root.app
            dpr: root.dpr
            onOpened: item => root.open(item)
        }
        MusicSectionHero {
            id: hero
            visible: root.look === "playlist-hero" && feed.items.length > 0
            width: parent.width
            head: feed.head
            items: feed.items
            size: root.section?.size ?? "m"
            app: root.app
            dpr: root.dpr
        }
    }
}
