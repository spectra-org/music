pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/music.js" as Words
import "../../../../../modules/music/spoken.js" as S

// A series' or a collection's page, laid out like the book and show
// pages: back and where it came from; the hero (its first three
// covers stacked, "SERIES · 4 BOOKS", the name, the author (a link), the
// segments and "1 of 4 finished · 41 h 12 min", the description, Continue
// (the book in progress, else the next one not started; "Listen again"
// once all are finished)); then the books in order with their places
// (MusicSeriesRow; a collection's episodes as MusicEpisodeRow). Scrolls
// as one.
//   app: the MusicApp; page: {view: "series" | "collection", id, name,
//   crumb, library}; dpr
Item {
    id: root

    property var app: null
    property var page: ({
            view: "series"
        })
    property real dpr: 1

    readonly property string kind: page?.view === "collection" ? "collection" : "series"
    readonly property var head: feed.head
    readonly property var items: feed.items
    readonly property var books: items.filter(i => i.kind === "book")
    readonly property string author: (books[0]?.authors ?? [])[0] ?? ""
    // The one to go on with: in progress (in order), else the first not
    // started, else (all finished) the first.
    readonly property var next: books.find(b => S.bookState(b) === "in_progress") ?? books.find(b => S.bookState(b) === "new") ?? null
    // The place column: as wide as the widest "#2.5" or
    // "Book 3" (at most a quarter of the row), the same on every row; none
    // when no book has a place.
    readonly property var places: kind === "series" ? books.map(b => S.placeText(b.series_pos)) : []
    readonly property real placeWidth: places.some(p => p !== "") ? Math.min(Math.max(Look.control.sm, widest.implicitWidth), width / 4) : 0

    // Order by hand: "Change order" gives every row Move up / Move down;
    // kept by the service (music/series-order.json), never on the server
    // unless "Save to Audiobookshelf" is pressed; "Order by place" drops it.
    property bool arranging: page?.arrange ?? false
    property string saveState: ""
    readonly property string seriesKey: (head?.id ?? "") !== "" ? head.id : "name:" + (head?.name ?? page?.name ?? "")
    readonly property bool byHand: head?.by_hand ?? false

    // A book's index (a delegate's modelData is a copy, not the object).
    function at(id: string): int {
        return books.findIndex(b => b.id === id);
    }
    function move(i: int, dir: int): void {
        const ids = books.map(b => b.id);
        const j = i + dir;
        if (j < 0 || j >= ids.length)
            return;
        [ids[i], ids[j]] = [ids[j], ids[i]];
        Music.setSeriesOrder(seriesKey, ids, null);
    }

    Label {
        id: widest
        visible: false
        role: "title"
        tabular: true
        text: root.places.reduce((w, p) => p.length > w.length ? p : w, "")
    }

    function focusFirst(): void {
        list.forceActiveFocus();
    }

    MusicSpokenFeed {
        id: feed
        kind: root.kind
        args: Object.assign((root.page?.id ?? "") !== "" ? {
            id: root.page.id
        } : {
            series: root.page?.name ?? ""
        }, (root.page?.library ?? "") !== "" ? {
            library: root.page.library
        } : ({}))
    }

    MusicBackRow {
        id: backRow
        crumb: root.page?.crumb ?? ""
        onBack: root.app.router.back()
    }

    ListView {
        id: list
        anchors.top: backRow.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        spacing: Look.space.xs / 2
        boundsBehavior: Flickable.StopAtBounds
        model: root.items

        WheelScroll {
            view: list
        }

        header: Column {
            width: list.width
            bottomPadding: Look.space.lg

            MusicSpokenHero {
                width: parent.width
                art: MusicStack {
                    items: root.items.slice(0, 3).concat(root.items.length === 0 && root.head ? [root.head] : [])
                    dpr: root.dpr
                }
                kind: (root.kind === "series" ? "Series · " : root.head?.playlist ? "Playlist · " : "Collection · ") + (root.head?.media === "podcast" ? Words.count(root.items.length, "episode") : Words.count(root.books.length, "book"))
                title: root.head?.name ?? root.page?.name ?? ""
                sub: root.kind === "series" ? root.author : ""
                subLink: root.author !== ""
                onSubClicked: root.app.router.openGroup("author", root.author, "")
                description: root.head?.description ?? ""

                Row {
                    visible: (root.head?.books ?? 0) > 0
                    spacing: Look.space.md
                    height: Look.control.sm

                    MusicSegments {
                        anchors.verticalCenter: parent.verticalCenter
                        width: MusicLook.heroBar
                        books: root.head?.books ?? 0
                        finished: root.head?.finished ?? 0
                        inProgress: root.head?.in_progress ?? 0
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        role: "label"
                        color: Theme.primary
                        text: [S.groupState(root.head), (root.head?.duration ?? 0) > 0 ? S.hm(root.head.duration) : ""].filter(x => x !== "").join(" · ")
                    }
                }
                Item {
                    width: 1
                    height: Look.space.xs
                }
                Flow {
                    width: parent.width
                    spacing: Look.space.sm

                    Button {
                        id: continueButton
                        enabled: root.items.length > 0
                        icon: "play_arrow"
                        text: root.next === null ? "Listen again" : S.bookState(root.next) === "in_progress" ? "Continue · " + root.next.title : (root.next === root.books[0] ? "Start · " : "Next · ") + root.next.title
                        onClicked: Music.playSpoken((root.next ?? root.items[0]).id)
                    }
                    Button {
                        visible: root.kind === "series" && root.books.length > 1
                        kind: "tonal"
                        icon: root.arranging ? "check" : "swap_vert"
                        text: root.arranging ? "Done" : "Change order"
                        onClicked: {
                            root.arranging = !root.arranging;
                            root.saveState = "";
                        }
                    }
                    Button {
                        visible: root.arranging && root.byHand
                        kind: "tonal"
                        icon: "format_list_numbered"
                        text: "Order by place"
                        onClicked: Music.setSeriesOrder(root.seriesKey, [], null)
                    }
                    Button {
                        visible: root.arranging && (root.head?.id ?? "") !== ""
                        enabled: root.saveState !== "saving"
                        kind: "tonal"
                        icon: "cloud_upload"
                        text: ({
                                saving: "Saving…",
                                saved: "Saved to Audiobookshelf",
                                failed: "Couldn't save · retry"
                            })[root.saveState] ?? "Save to Audiobookshelf"
                        onClicked: {
                            root.saveState = "saving";
                            Music.saveSeriesOrder(root.seriesKey, r => root.saveState = r?.ok ? "saved" : "failed");
                        }
                    }
                }
            }
        }

        delegate: Loader {
            id: cell
            required property var modelData
            width: list.width
            sourceComponent: cell.modelData.kind === "episode" ? episodeRow : bookRow

            Component {
                id: bookRow
                MusicSeriesRow {
                    item: cell.modelData
                    place: root.kind === "series" ? (cell.modelData.series_pos ?? "") : ""
                    placeWidth: root.placeWidth
                    arranging: root.arranging
                    first: root.at(cell.modelData.id) <= 0
                    last: root.at(cell.modelData.id) === root.books.length - 1
                    onMoved: dir => root.move(root.at(cell.modelData.id), dir)
                    dpr: root.dpr
                    onOpened: root.app.router.openItem(cell.modelData)
                }
            }
            Component {
                id: episodeRow
                MusicEpisodeRow {
                    episode: cell.modelData
                    thumb: true
                    dpr: root.dpr
                }
            }
        }
    }

    MusicStatus {
        anchors.fill: parent
        visible: root.head === null && feed.error !== ""
        status: "error"
        error: feed.error
    }
}
