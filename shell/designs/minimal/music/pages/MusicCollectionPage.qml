pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Artists (A–Z), Playlists or Genres: the view options (grid |
// list, card size, fields), then the items; a click or Enter opens one.
//   app: the MusicApp; kind: "artists" | "playlists" | "genres"
Item {
    id: root

    property var app: null
    property string kind: "artists"
    property real dpr: 1

    readonly property var opts: MusicLayout.pageOptsOf(app?.layout ?? null, kind)
    readonly property bool asList: opts.look === "list"
    // The kept list at once; an answer equal to it (the same object) is
    // skipped, so nothing re-renders.
    property var first: null
    readonly property var items: first?.items ?? []
    property bool loaded: first !== null
    property string error: ""

    function load(): void {
        const k = kind;
        Music.list(k, {}, r => {
            // The page may be gone by the time the reply comes (fast switching).
            if (!root || k !== root.kind)
                return;
            root.loaded = true;
            root.error = r.ok ? "" : (r.error ?? "server");
            if (r.ok && r !== root.first)
                root.first = r;
        });
    }
    function focusFirst(): void {
        if (asList)
            list.forceFirst();
        else
            grid.forceActiveFocus();
    }
    function reset(): void {
        first = Music.cached(kind, {});
        error = "";
        if (!Music.fresh(kind, {}))
            Qt.callLater(load);
    }
    onKindChanged: reset()
    Component.onCompleted: reset()
    Connections {
        target: Music
        function onLibraryRevChanged() {
            root.load();
        }
        function onEpochChanged() {
            root.load();
        }
    }

    MusicPageOptions {
        id: head
        width: parent.width
        app: root.app
        page: root.kind
    }

    MusicGrid {
        id: grid
        visible: !root.asList
        anchors.top: head.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        items: root.items
        size: root.opts.size ?? "m"
        fields: root.opts.fields ?? null
        dpr: root.dpr
        onOpened: item => root.app.router.openItem(item)
        onPlayed: item => root.app.router.playItem(item)
    }
    MusicItemList {
        id: list
        visible: root.asList
        anchors.top: head.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        items: root.items
        dpr: root.dpr
        onOpened: item => root.app.router.openItem(item)
    }

    MusicStatus {
        anchors.fill: grid
        visible: root.loaded && root.items.length === 0
        status: root.error !== "" ? "error" : "empty"
        error: root.error
    }
}
