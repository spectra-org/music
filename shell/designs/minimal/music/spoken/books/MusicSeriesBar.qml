pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Widgets
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/spoken.js" as S

// The series bar under a book's hero: the
// previous book (cover, title, "Book 1 · finished") at the left, the
// series' name (a link to its page) and "Book 2 of 4 · 1 finished" in the
// middle, the next book at the right; each side opens its book. Hidden
// for a book without a series (or a series of one).
//   book: the shown book; app: the MusicApp; dpr
Item {
    id: root

    property var book: null
    property var app: null
    property real dpr: 1

    readonly property var books: feed.items.filter(i => i.kind === "book")
    readonly property int at: books.findIndex(b => Music.sameId(b.id, book?.id ?? ""))
    readonly property var prev: at > 0 ? books[at - 1] : null
    readonly property var next: at >= 0 && at < books.length - 1 ? books[at + 1] : null

    visible: (book?.series ?? "") !== "" && books.length > 1 && at >= 0
    height: visible ? MusicLook.seriesBar : 0

    MusicSpokenFeed {
        id: feed
        kind: (root.book?.series ?? "") !== "" ? "series" : ""
        args: ({
                series: root.book?.series ?? ""
            })
    }

    Rectangle {
        anchors.fill: parent
        radius: Look.radiusNormal
        color: Theme.surface
        border.width: Look.style === "outlined" ? Look.stroke.hairline : 0
        border.color: Theme.outlineVariant
    }

    component Side: ListRow {
        id: side
        property var item: null
        property bool atRight: false
        visible: item !== null
        width: Math.min(wantW, root.width / 3)
        readonly property real wantW: Look.icon.lg + MusicLook.thumb + 3 * Look.space.sm + Math.max(t1.implicitWidth, t2.implicitWidth) + Look.space.md
        height: parent.height - Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        radius: Look.radiusSmall
        Accessible.name: item?.title ?? ""
        onClicked: root.app.router.go({
            view: "book",
            id: side.item.id,
            name: side.item.title,
            crumb: root.book?.title ?? ""
        })

        Row {
            anchors.verticalCenter: parent.verticalCenter
            x: side.atRight ? parent.width - width - Look.space.sm : Look.space.sm
            spacing: Look.space.sm
            layoutDirection: side.atRight ? Qt.RightToLeft : Qt.LeftToRight

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: side.atRight ? "chevron_right" : "chevron_left"
                size: Look.icon.lg
                color: Theme.onSurfaceVariant
            }
            MusicCover {
                anchors.verticalCenter: parent.verticalCenter
                width: MusicLook.thumb
                height: width
                item: side.item
                dpr: root.dpr
                radius: Look.radiusSmall
            }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: side.width - Look.icon.lg - MusicLook.thumb - 3 * Look.space.sm - Look.space.sm

                Label {
                    id: t1
                    width: parent.width
                    horizontalAlignment: side.atRight ? Text.AlignRight : Text.AlignLeft
                    role: "bodyStrong"
                    elide: Text.ElideRight
                    text: side.item?.title ?? ""
                }
                Label {
                    id: t2
                    width: parent.width
                    horizontalAlignment: side.atRight ? Text.AlignRight : Text.AlignLeft
                    role: "caption"
                    color: Theme.onSurfaceVariant
                    elide: Text.ElideRight
                    text: side.item ? [S.bookWord(side.item.series_pos), S.bookState(side.item) === "played" ? "finished" : S.progressText(side.item)].filter(x => x !== "").join(" · ") : ""
                }
            }
        }
    }

    Side {
        x: Look.space.xs
        item: root.prev
    }
    Column {
        id: middle
        anchors.centerIn: parent

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "bodyStrong"
            color: Theme.primary
            text: root.book?.series ?? ""

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.app.router.openGroup("series", root.book.series, "")
            }
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "caption"
            color: Theme.onSurfaceVariant
            text: (S.bookWord(root.book?.series_pos) || "Book " + (root.at + 1)) + " of " + root.books.length + (feed.head?.finished > 0 ? " · " + feed.head.finished + " finished" : "")
        }
    }
    Side {
        x: root.width - width - Look.space.xs
        item: root.next
        atRight: true
    }
}
