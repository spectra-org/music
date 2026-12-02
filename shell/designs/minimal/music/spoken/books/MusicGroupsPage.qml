pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/music.js" as Words
import "../../../../../modules/music/spoken.js" as S

// Authors, Series and Collections as grids in
// the Library's family: a count line, state chips with counts (Authors:
// All · In progress; Series: All · In progress · Not started · Finished;
// Collections: All · In progress) and the sort chip, then the tiles
// (round photos or initials; stacked covers with segments). A click opens
// the author's, the series' or the collection's page.
//   app: the MusicApp; page: the router's page ({view, filter, sort, desc,
//   library}); dpr
Item {
    id: root

    property var app: null
    property var page: ({
            view: "book_authors"
        })
    property real dpr: 1

    readonly property string view: page?.view ?? "book_authors"
    readonly property string spaceId: page?.library ?? ""
    readonly property string filter: page?.filter ?? "all"
    readonly property string sort: page?.sort ?? "name"
    readonly property bool desc: page?.desc === true
    readonly property string noun: ({
            book_authors: "author",
            book_series: "series",
            book_collections: "collection"
        })[view] ?? "item"
    function stateOf(g: var): string {
        return (g.books ?? 0) > 0 && (g.finished ?? 0) >= g.books ? "played" : (g.in_progress ?? 0) > 0 || (g.finished ?? 0) > 0 ? "in_progress" : "new";
    }
    readonly property var counts: {
        const c = {
            all: feed.items.length,
            in_progress: 0,
            "new": 0,
            played: 0
        };
        for (const g of feed.items)
            c[stateOf(g)]++;
        return c;
    }
    readonly property var shown: {
        const v = filter === "all" ? feed.items.slice() : filter === "started" ? feed.items.filter(g => stateOf(g) !== "new") : feed.items.filter(g => stateOf(g) === filter);
        const t = x => String(x ?? "").toLowerCase();
        if (sort === "books")
            v.sort((a, b) => (b.books ?? 0) - (a.books ?? 0));
        else if (sort === "progress")
            v.sort((a, b) => (b.finished ?? 0) / Math.max(1, b.books ?? 0) - (a.finished ?? 0) / Math.max(1, a.books ?? 0));
        else
            v.sort((a, b) => t(a.name).localeCompare(t(b.name)));
        return desc ? v.reverse() : v;
    }

    function focusFirst(): void {
        grid.forceActiveFocus();
    }

    MusicSpokenFeed {
        id: feed
        kind: root.view
        args: root.spaceId !== "" ? {
            library: root.spaceId
        } : ({})
    }
    MusicBookIndex {
        id: index
        library: root.spaceId
    }

    Label {
        id: countLine
        width: parent.width
        role: "body"
        color: Theme.onSurfaceVariant
        text: !feed.loaded ? "" : root.noun === "series" ? feed.items.length + " series" : Words.count(feed.items.length, root.noun)
    }
    Item {
        id: chips
        anchors.top: countLine.bottom
        anchors.topMargin: Look.space.md
        width: parent.width
        height: Look.control.sm

        MusicFilterChips {
            anchors.verticalCenter: parent.verticalCenter
            current: root.filter
            chips: root.view === "book_series" ? [
                {
                    key: "all",
                    text: "All",
                    count: -1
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
            ] : [
                {
                    key: "all",
                    text: "All",
                    count: -1
                },
                // Authors and collections: started (some finished or in
                // progress).
                {
                    key: "started",
                    text: "In progress",
                    count: root.counts.in_progress + root.counts.played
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

    MusicGroupGrid {
        id: grid
        anchors.top: chips.bottom
        anchors.topMargin: Look.space.lg
        anchors.bottom: parent.bottom
        width: parent.width
        items: root.shown
        index: index
        dpr: root.dpr
        onOpened: item => root.app.router.openItem(item)
    }

    MusicStatus {
        anchors.fill: grid
        visible: feed.loaded && feed.items.length === 0
        status: feed.error !== "" ? "error" : "empty"
        error: feed.error
    }

    MusicSortMenu {
        id: sortMenu
        anchors.fill: parent
        sort: root.sort
        desc: root.desc
        options: root.view === "book_series" ? [
            {
                key: "name",
                text: "A-Z"
            },
            {
                key: "progress",
                text: "Progress"
            },
            {
                key: "books",
                text: "Most books"
            }
        ] : [
            {
                key: "name",
                text: "A-Z"
            },
            {
                key: "books",
                text: root.view === "book_authors" ? "Most books" : "Most items"
            }
        ]
        onPicked: (key, desc) => root.app.router.patch({
                sort: key,
                desc: desc
            })
    }
}
