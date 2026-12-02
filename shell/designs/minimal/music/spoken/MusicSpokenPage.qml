pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/music.js" as Words
import "../../../../modules/music/spoken.js" as S

// The podcast and audiobook list pages: Library
// (books, sort chips: recently added, title, author, last listened; an
// author's, a series' or a collection's books with a back line, the group's
// line, description and an author's series), Authors, Series and
// Collections (a row each with the image or first cover and the count, a
// click shows their books), Shows (with new episodes' tags) and
// Latest episodes (rows with the show's cover). A click opens a book or a
// show; the cover's play button plays from where it was.
//   app: the MusicApp; page: the router's page ({view, sort, author,
//   series, collection, group (the group's id), name, crumb}); dpr
Item {
    id: root

    property var app: null
    property var page: ({
            view: "books"
        })
    property real dpr: 1

    readonly property string view: page?.view ?? "books"
    // An author's, a series' or a collection's books: the
    // group from `author` / `series` / `collection` (by its id when the page
    // has one, `group`, else by name) as the head, its description under
    // the title, an author's series as chips.
    readonly property string groupKind: view !== "books" ? "" : (page?.collection ?? "") !== "" ? "collection" : (page?.series ?? "") !== "" ? "series" : (page?.author ?? "") !== "" ? "author" : ""
    readonly property bool filtered: groupKind !== ""
    readonly property var groupHead: filtered ? feed.head : null
    readonly property var groupSeries: filtered ? feed.items.filter(i => i.kind === "series") : []
    readonly property var groupArgs: {
        if ((page?.group ?? "") !== "")
            return {
                id: page.group
            };
        if (groupKind === "series")
            return {
                series: page.series
            };
        if (groupKind === "author")
            return {
                author: page.author
            };
        return {
            id: page?.collection ?? ""
        };
    }
    readonly property var sorts: [
        {
            key: "added",
            text: "Recently added"
        },
        {
            key: "recent",
            text: "Last listened"
        },
        {
            key: "title",
            text: "Title"
        },
        {
            key: "author",
            text: "Author"
        }
    ]
    readonly property string sort: page?.sort ?? "added"
    readonly property bool grid: view === "books" || view === "shows"
    readonly property string spaceId: page?.library ?? ""
    // Shows: all or with new episodes, by the latest
    // episode (default) or A-Z; Latest episodes: unplayed (default), in
    // progress or all, grouped This week / Last week / Earlier.
    property string showFilter: "all"
    property bool showsAlpha: false
    property string epFilter: "new"
    readonly property int newCount: feed.items.reduce((n, s) => n + (s.new_episodes ?? 0), 0)
    readonly property var gridItems: {
        if (filtered)
            return feed.items.filter(i => i.kind === "book" || i.kind === "episode");
        if (view !== "shows")
            return feed.items;
        const v = showFilter === "new" ? feed.items.filter(s => (s.new_episodes ?? 0) > 0) : feed.items.slice();
        return showsAlpha ? v : v.sort((a, b) => (b.latest ?? 0) - (a.latest ?? 0));
    }
    readonly property var epCounts: ({
            "new": feed.items.filter(e => S.state(e.progress) === "new").length,
            "in_progress": feed.items.filter(e => S.state(e.progress) === "in_progress").length
        })
    readonly property var listItems: {
        if (view !== "episodes")
            return feed.items;
        const now = Music.now;
        const v = (epFilter === "all" ? feed.items : feed.items.filter(e => S.state(e.progress) === epFilter)).slice().sort((a, b) => (b.published ?? 0) - (a.published ?? 0));
        const out = [];
        let last = "";
        for (const e of v) {
            const g = S.weekGroup(e.published, now);
            if (g !== last)
                out.push({
                    kind: "heading",
                    text: g
                });
            last = g;
            out.push(e);
        }
        return out;
    }

    function focusFirst(): void {
        if (grid)
            gridView.forceActiveFocus();
        else
            listView.itemAtIndex(0)?.forceActiveFocus();
    }

    MusicSpokenFeed {
        id: feed
        kind: root.filtered ? root.groupKind : root.view
        // A space (a separate library): its own items only.
        args: Object.assign(root.filtered ? root.groupArgs : root.view === "books" ? {
            sort: root.sort,
            author: root.page?.author ?? "",
            series: root.page?.series ?? "",
            offset: 0,
            size: 500
        } : root.view === "episodes" ? {
            offset: 0,
            size: 100
        } : ({}), root.spaceId !== "" ? {
            library: root.spaceId
        } : ({}))
    }

    Item {
        id: head
        width: parent.width
        height: Look.control.lg

        IconButton {
            id: backButton
            visible: root.filtered
            anchors.verticalCenter: parent.verticalCenter
            size: MusicLook.headerSize
            icon: "arrow_back"
            accessibleName: "Back"
            onClicked: root.app.router.back()
        }
        Label {
            visible: root.filtered
            anchors.left: backButton.right
            anchors.leftMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            role: "title"
            text: ({
                    author: "Books by ",
                    series: "Series · ",
                    collection: "Collection · "
                })[root.groupKind] + (root.page?.name ?? "")
        }
        Label {
            visible: root.filtered && text !== ""
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: S.groupLine(root.groupHead)
        }
        Flow {
            visible: root.view === "books" && !root.filtered
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            spacing: Look.space.xs

            Repeater {
                model: root.sorts

                Chip {
                    id: chip
                    required property var modelData
                    kind: root.sort === modelData.key ? "accent" : "surface"
                    text: modelData.text

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.app.router.patch({
                            sort: chip.modelData.key
                        })
                    }
                }
            }
        }
        // Shows: a summary, the filter and the order.
        Row {
            visible: root.view === "shows"
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.xs

            Repeater {
                model: [
                    {
                        key: "all",
                        text: "All"
                    },
                    {
                        key: "new",
                        text: "With new"
                    }
                ]

                Chip {
                    id: sf
                    required property var modelData
                    kind: root.showFilter === modelData.key ? "accent" : "surface"
                    text: modelData.text

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.showFilter = sf.modelData.key
                    }
                }
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                leftPadding: Look.space.sm
                role: "bodySmall"
                color: Theme.onSurfaceVariant
                text: Words.count(feed.items.length, "show") + (root.newCount > 0 ? " · " + root.newCount + " new" : "")
            }
        }
        Chip {
            visible: root.view === "shows"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            kind: "surface"
            icon: "swap_vert"
            text: root.showsAlpha ? "A-Z" : "Latest episode"

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.showsAlpha = !root.showsAlpha
            }
        }
        // Latest episodes: the filter.
        Row {
            visible: root.view === "episodes"
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.xs

            Repeater {
                model: [
                    {
                        key: "new",
                        text: "Unplayed · " + root.epCounts["new"]
                    },
                    {
                        key: "in_progress",
                        text: "In progress · " + root.epCounts["in_progress"]
                    },
                    {
                        key: "all",
                        text: "All"
                    }
                ]

                Chip {
                    id: ef
                    required property var modelData
                    kind: root.epFilter === modelData.key ? "accent" : "surface"
                    text: modelData.text

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.epFilter = ef.modelData.key
                    }
                }
            }
        }
        Label {
            visible: root.view === "book_authors" || root.view === "book_series" || root.view === "book_collections"
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: root.view === "book_series" ? feed.items.length + " series" : root.view === "book_collections" ? Words.count(feed.items.length, "collection") : Words.count(feed.items.length, "author")
        }
    }

    // The group's description and an author's series (plain until a mockup
    // is picked).
    Column {
        id: about
        anchors.top: head.bottom
        anchors.topMargin: shown ? Look.space.sm : 0
        width: parent.width
        readonly property bool shown: root.filtered && (desc.text !== "" || root.groupSeries.length > 0)
        visible: shown
        height: shown ? implicitHeight : 0
        spacing: Look.space.sm

        Label {
            id: desc
            visible: text !== ""
            width: parent.width
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            wrapMode: Text.WordWrap
            maximumLineCount: 3
            elide: Text.ElideRight
            text: root.groupHead?.description ?? ""
        }
        Flow {
            visible: root.groupSeries.length > 0
            width: parent.width
            spacing: Look.space.xs

            Repeater {
                model: root.groupSeries

                Chip {
                    id: sc
                    required property var modelData
                    kind: "surface"
                    icon: "collections_bookmark"
                    text: modelData.name

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.app.router.openItem(sc.modelData)
                    }
                }
            }
        }
    }

    MusicGrid {
        id: gridView
        visible: root.grid
        anchors.top: about.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        items: root.grid ? root.gridItems : []
        lines: 3
        dpr: root.dpr
        onOpened: item => root.app.router.openItem(item)
        onPlayed: item => root.app.router.playItem(item)
    }

    ListView {
        id: listView
        visible: !root.grid
        anchors.top: about.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        spacing: Look.space.xs / 2
        boundsBehavior: Flickable.StopAtBounds
        model: root.grid ? [] : root.listItems

        WheelScroll {
            view: listView
        }

        delegate: Loader {
            id: cell
            required property var modelData
            width: listView.width
            sourceComponent: cell.modelData.kind === "heading" ? headingRow : root.view === "episodes" ? episodeRow : groupRow

            Component {
                id: headingRow
                Label {
                    topPadding: Look.space.md
                    bottomPadding: Look.space.xs
                    leftPadding: Look.space.sm
                    role: "label"
                    color: Theme.onSurfaceVariant
                    text: cell.modelData.text.toUpperCase()
                }
            }

            Component {
                id: episodeRow
                MusicEpisodeRow {
                    episode: cell.modelData
                    thumb: true
                    dpr: root.dpr
                    onMenuRequested: anchor => root.app?.showSpokenMenu(cell.modelData, anchor, "")
                }
            }
            Component {
                id: groupRow
                ListRow {
                    height: Look.control.lg
                    radius: Look.radiusNormal
                    Accessible.name: cell.modelData.name
                    onClicked: root.app.router.openItem(cell.modelData)

                    // The author's image, the series' or collection's first cover, else
                    // the glyph.
                    MusicCover {
                        id: glyph
                        x: Look.space.sm
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.height - Look.space.sm
                        height: width
                        item: cell.modelData
                        dpr: root.dpr
                        radius: cell.modelData.kind === "author" ? width / 2 : Look.radiusSmall
                    }
                    Label {
                        anchors.left: glyph.right
                        anchors.leftMargin: Look.space.md
                        anchors.right: count.left
                        anchors.rightMargin: Look.space.md
                        anchors.verticalCenter: parent.verticalCenter
                        role: "bodyStrong"
                        elide: Text.ElideRight
                        text: cell.modelData.name
                    }
                    Label {
                        id: count
                        anchors.right: chevron.left
                        anchors.rightMargin: Look.space.sm
                        anchors.verticalCenter: parent.verticalCenter
                        role: "bodySmall"
                        color: Theme.onSurfaceVariant
                        text: S.groupLine(cell.modelData)
                    }
                    Icon {
                        id: chevron
                        anchors.right: parent.right
                        anchors.rightMargin: Look.space.md
                        anchors.verticalCenter: parent.verticalCenter
                        name: "chevron_right"
                        size: Look.icon.md
                        color: Theme.onSurfaceVariant
                    }
                }
            }
        }
    }

    MusicStatus {
        anchors.fill: gridView
        visible: feed.loaded && feed.items.length === 0
        status: feed.error !== "" ? "error" : "empty"
        error: feed.error
    }
}
