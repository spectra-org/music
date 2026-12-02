pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// "Your playlists" in the sidebar: a header (the sort: the
// server's order or A-Z, remembered; all playlists) and the playlists as
// rows (cover, name, "Playlist · N songs"); the open one tinted, the one
// playing (started from it here) in primary with a speaker; a click opens
// it. Scrolls on its own. Set width and height.
//   app: the MusicApp
Item {
    id: root

    property var app: null
    property real dpr: 1

    // The kept list at once; an equal answer (the same object) is skipped.
    property var first: null
    readonly property var items: first?.items ?? []
    readonly property bool alpha: app?.layout.playlistSort === "alpha"
    readonly property var shown: alpha ? items.slice().sort((a, b) => (a.name ?? "").localeCompare(b.name ?? "", undefined, {
            sensitivity: "base"
        })) : items
    readonly property string playingId: Music.player !== null && Music.playingFrom?.kind === "playlist" ? Music.playingFrom.id : ""

    function load(): void {
        Music.list("playlists", {}, r => {
            if (root && r.ok && r !== root.first)
                root.first = r;
        });
    }
    Component.onCompleted: {
        first = Music.cached("playlists", {});
        if (!Music.fresh("playlists", {}))
            Qt.callLater(load);
    }
    Connections {
        target: Music
        function onLibraryRevChanged() {
            root.load();
        }
        function onEpochChanged() {
            root.load();
        }
    }

    // The same section header as Podcasts and Audiobooks.
    readonly property bool folded: (app?.layout.folded ?? []).includes("playlists")
    MusicNavSection {
        id: head
        width: parent.width
        text: "Your playlists"
        folded: root.folded
        onToggled: root.app.setLayout("folded", root.folded ? root.app.layout.folded.filter(x => x !== "playlists") : (root.app.layout.folded ?? []).concat(["playlists"]))

        IconButton {
            size: "sm"
            kind: "plain"
            icon: root.alpha ? "sort_by_alpha" : "sort"
            accessibleName: root.alpha ? "Sorted A-Z; sort as on the server" : "Sort A-Z"
            onClicked: root.app.setLayout("playlistSort", root.alpha ? "server" : "alpha")
        }
        IconButton {
            size: "sm"
            kind: "plain"
            icon: "chevron_right"
            accessibleName: "All playlists"
            onClicked: root.app.router.tab("playlists", null)
        }
    }

    ListView {
        id: playlistList
        anchors.top: head.bottom
        anchors.topMargin: Look.space.xs
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        spacing: Look.space.xs / 2
        boundsBehavior: Flickable.StopAtBounds
        visible: !root.folded
        model: Music.hidden ? [] : root.shown

        WheelScroll {
            view: playlistList
        }

        delegate: ListRow {
            id: row
            required property var modelData
            readonly property bool playing: Music.sameId(root.playingId, modelData.id)
            width: ListView.view.width
            height: Look.control.lg + Look.space.xs
            radius: Look.radiusNormal
            selected: playing || root.app?.router.page.view === "playlist" && Music.sameId(root.app?.router.page.id, modelData.id)
            Accessible.name: modelData.name ?? ""
            onClicked: root.app.router.openItem(modelData)

            MusicCover {
                id: thumb
                x: Look.space.sm
                anchors.verticalCenter: parent.verticalCenter
                width: MusicLook.thumb
                height: MusicLook.thumb
                item: row.modelData
                dpr: root.dpr
                radius: Look.radiusSmall
            }
            Column {
                anchors.left: thumb.right
                anchors.leftMargin: Look.space.md
                anchors.right: mark.visible ? mark.left : parent.right
                anchors.rightMargin: Look.space.sm
                anchors.verticalCenter: parent.verticalCenter

                Label {
                    width: parent.width
                    role: "bodyStrong"
                    color: row.playing || row.selected ? Theme.primary : row.fg
                    elide: Text.ElideRight
                    text: row.modelData.name ?? ""
                }
                Label {
                    width: parent.width
                    role: "bodySmall"
                    color: row.fgVariant
                    elide: Text.ElideRight
                    text: row.modelData.songs !== undefined ? row.modelData.songs + (row.modelData.songs === 1 ? " song" : " songs") : "Playlist"
                }
            }
            Icon {
                id: mark
                visible: row.playing
                anchors.right: parent.right
                anchors.rightMargin: Look.space.md
                anchors.verticalCenter: parent.verticalCenter
                name: Music.playing ? "volume_up" : "volume_mute"
                size: Look.icon.md
                color: Theme.primary
            }
        }
    }
}
