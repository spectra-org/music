pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/music.js" as Words
import "../../../../../modules/music/spoken.js" as S

// An author's page, laid out like the book and show pages: back
// and where it came from; the hero (the round photo or the initials,
// "AUTHOR · 4 BOOKS", the name, what is in progress or finished, the
// description, Continue (their book last listened) or Play (the first not
// started)); their series (stacked tiles), then their books (tiles as in
// the Library). Scrolls as one.
//   app: the MusicApp; page: {view: "author", id, name, crumb, library}; dpr
Item {
    id: root

    property var app: null
    property var page: ({
            view: "author"
        })
    property real dpr: 1

    readonly property var head: feed.head
    readonly property var books: feed.items.filter(i => i.kind === "book")
    readonly property var series: feed.items.filter(i => i.kind === "series")
    readonly property var going: books.filter(b => S.bookState(b) === "in_progress").sort((a, b) => (b.progress?.updated ?? 0) - (a.progress?.updated ?? 0))[0] ?? null
    readonly property var fresh: books.find(b => S.bookState(b) === "new") ?? null
    readonly property int gap: Look.space.md
    readonly property int columns: Math.max(1, Math.floor((width + gap) / (MusicLook.gridCover.m + gap)))
    readonly property int tile: Math.floor((width - (columns - 1) * gap) / columns)

    function focusFirst(): void {
        flick.forceActiveFocus();
    }

    MusicSpokenFeed {
        id: feed
        kind: "author"
        args: Object.assign((root.page?.id ?? "") !== "" ? {
            id: root.page.id
        } : {
            author: root.page?.name ?? ""
        }, (root.page?.library ?? "") !== "" ? {
            library: root.page.library
        } : ({}))
    }
    MusicBookIndex {
        id: index
        library: root.page?.library ?? ""
    }

    MusicBackRow {
        id: backRow
        crumb: root.page?.crumb ?? ""
        onBack: root.app.router.back()
    }

    Flickable {
        id: flick
        anchors.top: backRow.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: body.implicitHeight + Look.space.lg

        WheelScroll {
            view: flick
        }

        Column {
            id: body
            width: flick.width
            spacing: Look.space.xl

            MusicSpokenHero {
                width: parent.width
                art: MusicAuthorPhoto {
                    item: root.head ?? {
                        kind: "author",
                        name: root.page?.name ?? ""
                    }
                    dpr: root.dpr
                }
                kind: "Author · " + Words.count(root.books.length, "book")
                title: root.head?.name ?? root.page?.name ?? ""
                meta: [(root.head?.in_progress ?? 0) > 0 ? root.head.in_progress + " in progress" : "", (root.head?.finished ?? 0) > 0 ? root.head.finished + " finished" : "", root.series.length > 0 ? root.series.length + " series" : ""].filter(x => x !== "").join(" · ")
                description: root.head?.description ?? ""

                Item {
                    width: 1
                    height: Look.space.xs
                }
                Flow {
                    width: parent.width
                    spacing: Look.space.sm

                    Button {
                        visible: root.going !== null || root.fresh !== null
                        icon: "play_arrow"
                        text: root.going !== null ? "Continue · " + root.going.title : root.fresh !== null ? "Play · " + root.fresh.title : ""
                        onClicked: Music.playSpoken((root.going ?? root.fresh).id)
                    }
                }
            }

            Column {
                visible: root.series.length > 0
                width: parent.width
                spacing: Look.space.md

                Label {
                    role: "label"
                    color: Theme.onSurfaceVariant
                    text: "SERIES"
                }
                Flow {
                    width: parent.width
                    spacing: root.gap

                    Repeater {
                        model: root.series

                        MusicStackTile {
                            required property var modelData
                            item: modelData
                            covers: index.covers(modelData)
                            size: root.tile
                            dpr: root.dpr
                            onOpened: root.app.router.openItem(modelData)
                        }
                    }
                }
            }

            Column {
                visible: root.books.length > 0
                width: parent.width
                spacing: Look.space.md

                Label {
                    role: "label"
                    color: Theme.onSurfaceVariant
                    text: "BOOKS"
                }
                Flow {
                    width: parent.width
                    spacing: root.gap

                    Repeater {
                        model: root.books

                        MusicTile {
                            required property var modelData
                            item: modelData
                            size: root.tile
                            dpr: root.dpr
                            onOpened: root.app.router.openItem(modelData)
                            onPlayed: root.app.router.playItem(modelData)
                        }
                    }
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
