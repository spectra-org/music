pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/music.js" as Words
import "../../../../../modules/music/spoken.js" as S

// The audiobook Library like Albums and Shows:
// a count line ("38 books · 3 in progress · 12 finished"), a Continue strip
// (the books in progress, last listened first, one row; hidden with none
// or with the In progress chip), the state chips All · In progress · Not
// started · Finished with counts and the sort chip (Recently added,
// Recently listened, Title, Author, Series, Progress; again reverses),
// then the books as tiles (MusicTile: state line under the cover). The
// strip and the chips scroll with the grid. Filter and sort live in the
// router's page, so back returns to them.
//   app: the MusicApp; page: the router's page; dpr
Item {
    id: root

    property var app: null
    property var page: ({
            view: "books"
        })
    property real dpr: 1

    readonly property string spaceId: page?.library ?? ""
    readonly property string filter: page?.filter ?? "all"
    readonly property string sort: page?.sort ?? "added"
    readonly property bool desc: page?.desc === true
    readonly property var books: feed.items.filter(i => i.kind === "book")
    readonly property var counts: {
        const c = {
            all: books.length,
            in_progress: 0,
            "new": 0,
            played: 0
        };
        for (const b of books)
            c[S.bookState(b)]++;
        return c;
    }
    readonly property var shown: S.sortBooks(filter === "all" ? books : books.filter(b => S.bookState(b) === filter), sort, desc)
    // Removed from continue listening: not on the strip.
    readonly property var going: books.filter(b => S.bookState(b) === "in_progress" && !b.progress?.hidden).sort((a, b) => (b.progress?.updated ?? 0) - (a.progress?.updated ?? 0))

    function focusFirst(): void {
        grid.forceActiveFocus();
    }

    MusicSpokenFeed {
        id: feed
        kind: "books"
        args: Object.assign({
            sort: "added",
            offset: 0,
            size: 500
        }, root.spaceId !== "" ? {
            library: root.spaceId
        } : ({}))
    }

    Label {
        id: countLine
        width: parent.width
        role: "body"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: feed.loaded ? [Words.count(root.counts.all, "book"), root.counts.in_progress > 0 ? root.counts.in_progress + " in progress" : "", root.counts.played > 0 ? root.counts.played + " finished" : ""].filter(x => x !== "").join(" · ") : ""
    }

    // Fixed above the grid (a GridView header that grows scrolls out of view).
    Column {
        id: head
        anchors.top: countLine.bottom
        anchors.topMargin: Look.space.md
        width: parent.width
        spacing: Look.space.md

        Label {
            visible: strip.visible
            role: "label"
            color: Theme.onSurfaceVariant
            text: "CONTINUE"
        }
        Row {
            id: strip
            readonly property int cols: Math.max(1, Math.min(3, Math.floor((root.width + Look.space.md) / (MusicLook.panel + Look.space.md))))
            visible: root.filter !== "in_progress" && root.going.length > 0
            width: parent.width
            spacing: Look.space.md

            Repeater {
                model: root.going.slice(0, strip.cols)

                MusicContinueCard {
                    required property var modelData
                    width: (strip.width - (strip.cols - 1) * strip.spacing) / strip.cols
                    item: modelData
                    dpr: root.dpr
                    onOpened: root.app.router.openItem(modelData)
                    onPlayed: Music.playSpoken(modelData.id)
                    onMenuRequested: anchor => root.app?.showSpokenMenu(modelData, anchor, "continue")
                }
            }
        }
        Item {
            width: parent.width
            height: Look.control.sm

            MusicFilterChips {
                anchors.verticalCenter: parent.verticalCenter
                current: root.filter
                chips: [
                    {
                        key: "all",
                        text: "All",
                        count: root.counts.all
                    },
                    {
                        key: "in_progress",
                        text: "In progress",
                        count: root.counts.in_progress
                    },
                    {
                        key: "new",
                        text: "Not started",
                        count: root.counts["new"]
                    },
                    {
                        key: "played",
                        text: "Finished",
                        count: root.counts.played
                    }
                ]
                onPicked: key => root.app.router.patch({
                        filter: key
                    })
            }
            MusicSortChip {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                menu: sortMenu
            }
        }
    }

    MusicGrid {
        id: grid
        anchors.top: head.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        items: root.shown
        lines: 3
        dpr: root.dpr
        onOpened: item => root.app.router.openItem(item)
        onPlayed: item => root.app.router.playItem(item)
    }

    MusicStatus {
        anchors.fill: grid
        visible: feed.loaded && root.books.length === 0
        status: feed.error !== "" ? "error" : "empty"
        error: feed.error
    }

    MusicSortMenu {
        id: sortMenu
        anchors.fill: parent
        sort: root.sort
        desc: root.desc
        options: [
            {
                key: "added",
                text: "Recently added"
            },
            {
                key: "recent",
                text: "Recently listened"
            },
            {
                key: "title",
                text: "Title"
            },
            {
                key: "author",
                text: "Author"
            },
            {
                key: "series",
                text: "Series"
            },
            {
                key: "progress",
                text: "Progress"
            }
        ]
        onPicked: (key, desc) => root.app.router.patch({
                sort: key,
                desc: desc
            })
    }
}
