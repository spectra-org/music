pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Songs: every track by the picked sort (the sort chips; fields:
// artist, album, length), 100 at a time; Enter or a click plays the list
// from there. Needs the daemon's `songs` list (an older daemon: its error).
//   app: the MusicApp
Item {
    id: root

    property var app: null
    property real dpr: 1

    readonly property var opts: MusicLayout.pageOptsOf(app?.layout ?? null, "songs")
    readonly property string sort: app?.router.page.sort ?? opts.sort ?? "alpha"
    readonly property var fields: opts.fields ?? ["artist", "album", "duration"]
    readonly property string currentId: Music.track?.id ?? ""

    function focusFirst(): void {
        list.itemAtIndex(0)?.forceActiveFocus();
    }

    MusicPaged {
        id: paged
        kind: "songs"
        sort: root.sort
        pageSize: 100
    }

    MusicPageOptions {
        id: head
        width: parent.width
        app: root.app
        page: "songs"
        sorts: true
        opts: Object.assign({}, root.opts, {
            sort: root.sort
        })
        onSortPicked: key => root.app.router.patch({
                sort: key
            })
    }

    ListView {
        id: list
        anchors.top: head.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        spacing: Look.space.xs / 2
        boundsBehavior: Flickable.StopAtBounds
        keyNavigationEnabled: false
        model: paged.items
        onAtYEndChanged: {
            if (atYEnd && paged.items.length > 0)
                paged.loadMore();
        }

        WheelScroll {
            view: list
        }

        delegate: MusicTrackRow {
            required property var modelData
            required property int index
            width: ListView.view.width
            track: modelData
            thumb: true
            showArtist: root.fields.includes("artist")
            showAlbum: root.fields.includes("album")
            showDuration: root.fields.includes("duration")
            current: Music.sameId(modelData.id, root.currentId)
            dpr: root.dpr
            onActivated: Music.play(paged.items.map(t => t.id), index)
            onPlayNextRequested: Music.queueAdd([modelData.id], true)
            onQueueRequested: Music.queueAdd([modelData.id], false)
            onMenuRequested: anchor => root.app.showMenu(modelData, anchor)
        }
    }

    MusicStatus {
        anchors.fill: list
        visible: paged.loaded && paged.items.length === 0
        status: paged.error !== "" ? "error" : "empty"
        error: paged.error
    }
}
