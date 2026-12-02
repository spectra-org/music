pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// A book, laid out like the album page: the hero (cover, kind line with
// the series as a link, title, author as a link, reader · length ·
// chapters · year, description, how far, Continue / From the start /
// mark finished), the series bar, then the chapters (finished ones
// folded, Current scrolls to the current one). Scrolls as one.
//   app: the MusicApp; itemId; crumb; dpr
Item {
    id: root

    property var app: null
    property string itemId: ""
    property string crumb: ""
    property real dpr: 1

    readonly property var book: feed.head
    readonly property var progress: book?.progress ?? null
    readonly property bool current: Music.sameId(itemId, Music.track?.id ?? "")
    // While it plays, the player's position; else the provider's.
    readonly property real position: current ? Music.position : (progress?.position ?? 0)
    readonly property real length: current && Music.duration > 0 ? Music.duration : (book?.duration ?? 0)
    readonly property bool finished: !current && progress?.finished === true
    readonly property bool started: current || S.state(progress) === "in_progress"
    readonly property var chapters: book?.chapters ?? []
    readonly property int chapterAt: S.chapterAt(chapters, position)
    readonly property string chapterText: chapterAt >= 0 ? (chapterAt + 1) + " · " + (chapters[chapterAt].title || "Chapter " + (chapterAt + 1)) : ""

    function focusFirst(): void {
        flick.forceActiveFocus();
    }

    MusicSpokenFeed {
        id: feed
        kind: "book"
        args: ({
                id: root.itemId
            })
    }

    MusicBackRow {
        id: backRow
        crumb: root.crumb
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
            spacing: Look.space.lg

            MusicSpokenHero {
                width: parent.width
                art: MusicCover {
                    item: root.book ?? {
                        kind: "book",
                        id: root.itemId
                    }
                    dpr: root.dpr
                    radius: Look.radiusNormal
                }
                kind: "Audiobook"
                kindLink: root.book?.series ?? ""
                kindTail: S.bookWord(root.book?.series_pos)
                onKindClicked: root.app.router.openGroup("series", root.book.series, "")
                title: root.book?.title ?? ""
                sub: (root.book?.authors ?? []).join(", ")
                subLink: (root.book?.authors ?? []).length > 0
                onSubClicked: root.app.router.openGroup("author", root.book.authors[0], "")
                meta: S.bookFacts(root.book)
                description: root.book?.description ?? ""

                Item {
                    visible: root.started || root.finished
                    width: parent.width
                    height: visible ? Look.control.sm : 0

                    Rectangle {
                        id: track
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(parent.width / 2, MusicLook.heroBar)
                        height: Look.mediaTrack
                        radius: height / 2
                        color: Theme.surfaceContainerHighest

                        Rectangle {
                            width: parent.width * (root.finished ? 1 : root.length > 0 ? Math.min(1, root.position / root.length) : 0)
                            height: parent.height
                            radius: parent.radius
                            color: root.finished ? Theme.green : Theme.primary
                        }
                    }
                    Label {
                        anchors.left: track.right
                        anchors.leftMargin: Look.space.md
                        anchors.verticalCenter: parent.verticalCenter
                        role: "label"
                        color: root.finished ? Theme.green : Theme.primary
                        text: root.finished ? "Finished" + (root.progress?.updated ? " · " + S.monthYear(root.progress.updated) : "") : S.pct(root.length > 0 ? root.position / root.length : 0) + " · " + S.left(root.length - root.position)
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
                        id: playButton
                        text: root.current && Music.playing ? "Pause" : root.started ? "Continue" + (root.chapterText !== "" ? " · " + root.chapterText : "") : root.finished ? "Listen again" : "Play"
                        icon: root.current && Music.playing ? "pause" : "play_arrow"
                        enabled: root.book !== null
                        onClicked: {
                            if (root.current)
                                Music.playPause();
                            else if (root.finished)
                                Music.markPlayed(root.itemId, false, () => Music.playSpoken(root.itemId));
                            else
                                Music.playSpoken(root.itemId);
                        }
                    }
                    Button {
                        visible: root.started && !root.current
                        kind: "tonal"
                        text: "From the start"
                        icon: "replay"
                        onClicked: Music.markPlayed(root.itemId, false, () => Music.playSpoken(root.itemId))
                    }
                    IconButton {
                        icon: root.finished ? "remove_done" : "done_all"
                        accessibleName: root.finished ? "Mark unfinished" : "Mark finished"
                        enabled: root.book !== null
                        onClicked: Music.markPlayed(root.itemId, !root.finished, () => feed.load())
                    }
                }
            }

            MusicSeriesBar {
                width: parent.width
                book: root.book
                app: root.app
                dpr: root.dpr
            }

            MusicBookChapters {
                id: chapterList
                visible: root.chapters.length > 0
                width: parent.width
                chapters: root.chapters
                bookId: root.itemId
                position: root.position
                finished: root.finished
                onCurrentWanted: flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, chapterList.y + chapterList.currentY - flick.height / 3))
            }
        }
    }

    MusicStatus {
        anchors.fill: parent
        visible: root.book === null && feed.error !== ""
        status: "error"
        error: feed.error
    }
}
