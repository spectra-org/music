pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Albums: the sort chips and the view options (grid | list,
// card size, fields), then the albums, 60 at a time (the next page near
// the end). The sort comes from the page (Home's "All") or the page's
// options; picking one keeps it in both.
//   app: the MusicApp
Item {
    id: root

    property var app: null
    property real dpr: 1

    readonly property var opts: MusicLayout.pageOptsOf(app?.layout ?? null, "albums")
    readonly property string sort: app?.router.page.sort ?? opts.sort ?? "newest"
    readonly property bool asList: opts.look === "list"

    function focusFirst(): void {
        (asList ? list : grid).forceActiveFocus();
    }

    MusicPaged {
        id: paged
        kind: "albums"
        sort: root.sort
        pageSize: Music.albumsPage
    }

    MusicPageOptions {
        id: head
        width: parent.width
        app: root.app
        page: "albums"
        sorts: true
        // The page's sort shows as picked; a pick drops the page's own.
        opts: Object.assign({}, root.opts, {
            sort: root.sort
        })
        onSortPicked: key => root.app.router.patch({
                sort: key
            })
    }

    MusicGrid {
        id: grid
        visible: !root.asList
        anchors.top: head.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        items: paged.items
        size: root.opts.size ?? "m"
        fields: root.opts.fields ?? null
        dpr: root.dpr
        onOpened: item => root.app.router.openItem(item)
        onPlayed: item => root.app.router.playItem(item)
        onMoreWanted: paged.loadMore()
    }
    MusicItemList {
        id: list
        visible: root.asList
        anchors.top: head.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        items: paged.items
        dpr: root.dpr
        onOpened: item => root.app.router.openItem(item)
        onMoreWanted: paged.loadMore()
    }

    MusicStatus {
        anchors.fill: grid
        visible: paged.loaded && paged.items.length === 0
        status: paged.error !== "" ? "error" : "empty"
        error: paged.error
    }
}
