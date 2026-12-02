pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/spoken.js" as S

// A book's chapters on its page: a header
// ("Chapters 24 · 10 h 13 min" and a Current chip that brings the current
// one into view), the finished ones folded into one row ("Chapters 1–10 ·
// finished · 4 h 47 min", show opens them), the current one highlighted
// with its bar and time left (also while the book is not playing: where
// it was left), every chapter its own length. A click jumps there (the
// book playing) or plays the book.
//   chapters; bookId; position (where the book is, seconds); finished;
//   currentY (read: the current row's y in this item), currentWanted()
Column {
    id: root

    property var chapters: []
    property string bookId: ""
    property real position: 0
    property bool finished: false
    property bool unfolded: false

    signal currentWanted

    readonly property bool playing: Music.sameId(bookId, Music.track?.id ?? "")
    readonly property real at: playing ? Music.spoken.position : position
    readonly property int current: finished ? chapters.length : S.chapterAt(chapters, at)
    // Folded: the chapters before the current one (all once finished).
    readonly property int folded: unfolded ? 0 : Math.max(0, current)
    readonly property real total: chapters.reduce((s, c) => s + Math.max(0, c.end - c.start), 0)
    readonly property real foldedTime: chapters.slice(0, folded).reduce((s, c) => s + Math.max(0, c.end - c.start), 0)
    readonly property real currentY: list.y + (folded > 0 ? foldRow.height + list.spacing : 0) + Math.max(0, current - folded) * (Look.control.md + list.spacing)

    spacing: Look.space.sm

    Item {
        width: parent.width
        height: Look.control.sm

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.sm

            Label {
                id: head
                role: "title"
                text: "Chapters"
            }
            Label {
                anchors.baseline: head.baseline
                role: "body"
                color: Theme.onSurfaceVariant
                text: root.chapters.length + (root.total > 0 ? " · " + S.hm(root.total) : "")
            }
        }
        Chip {
            visible: !root.finished && root.current >= 0
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            kind: "surface"
            icon: "my_location"
            text: "Current"

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.currentWanted()
            }
        }
    }

    Column {
        id: list
        width: parent.width
        spacing: Look.space.xs / 2

        ListRow {
            id: foldRow
            visible: root.folded > 0
            width: parent.width
            height: Look.control.md
            radius: Look.radiusNormal
            activeFocusOnTab: true
            Accessible.name: "Show finished chapters"
            onClicked: root.unfolded = true
            Keys.onReturnPressed: root.unfolded = true

            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                color: "transparent"
                border.width: Look.stroke.hairline
                border.color: Theme.outlineVariant
            }
            Icon {
                id: check
                x: Look.space.sm + (Look.icon.lg - Look.icon.md) / 2
                anchors.verticalCenter: parent.verticalCenter
                name: "check"
                size: Look.icon.md
                color: Theme.onSurfaceVariant
            }
            Label {
                anchors.left: check.right
                anchors.leftMargin: Look.space.md
                anchors.right: show.left
                anchors.rightMargin: Look.space.md
                anchors.verticalCenter: parent.verticalCenter
                role: "body"
                color: Theme.onSurfaceVariant
                elide: Text.ElideRight
                text: (root.folded === 1 ? "Chapter 1" : "Chapters 1–" + root.folded) + " · finished" + (root.foldedTime > 0 ? " · " + S.hm(root.foldedTime) : "")
            }
            Label {
                id: show
                anchors.right: parent.right
                anchors.rightMargin: Look.space.md
                anchors.verticalCenter: parent.verticalCenter
                role: "label"
                text: "show"
            }
        }
        Repeater {
            model: root.chapters.slice(root.folded)

            MusicChapterRow {
                required property var modelData
                required property int index
                readonly property int n: index + root.folded
                width: list.width
                chapter: modelData
                number: n
                at: root.at
                state: n < root.current ? "done" : n === root.current ? "current" : "todo"
                onClicked: {
                    if (root.playing)
                        Music.chapterJump(n);
                    else
                        Music.playSpoken(root.bookId);
                }
            }
        }
    }
}
