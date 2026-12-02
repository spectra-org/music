import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// A book's chapter (the book page and the Chapters tab): its
// number (a check once heard, the equaliser while it plays), the title,
// its length or, while playing, the time left. A click jumps there (the
// book playing) or plays the book.
//   chapter: {title, start, end}; number (0-based); state: "done" | "current" | "todo"
//   at: where the book is (seconds; -1: the player's), for the current
//   one's bar and time left (also on a book not playing)
//   clicked()
ListRow {
    id: row

    property var chapter: null
    property int number: 0
    property string state: "todo"

    property real at: -1

    readonly property real length: chapter ? Math.max(0, chapter.end - chapter.start) : 0
    readonly property real pos: Math.max(0, Math.min(length, (at >= 0 ? at : Music.spoken.position) - (chapter?.start ?? 0)))

    height: Look.control.md
    radius: Look.radiusNormal
    selected: state === "current"
    activeFocusOnTab: true
    Accessible.name: chapter?.title ?? ""
    Keys.onReturnPressed: row.clicked()
    Keys.onEnterPressed: row.clicked()

    SelectionRing {
        radius: row.radius
        shown: row.activeFocus
    }
    Item {
        id: lead
        x: Look.space.sm
        width: Look.icon.lg
        height: parent.height

        Icon {
            anchors.centerIn: parent
            visible: row.state !== "todo"
            name: row.state === "current" ? "graphic_eq" : "check"
            size: Look.icon.md
            color: row.state === "current" ? Theme.primary : Theme.onSurfaceVariant
        }
        Label {
            anchors.centerIn: parent
            visible: row.state === "todo"
            role: "bodySmall"
            tabular: true
            color: Theme.onSurfaceVariant
            text: String(row.number + 1)
        }
    }
    Label {
        anchors.left: lead.right
        anchors.leftMargin: Look.space.sm
        anchors.right: bar.visible ? bar.left : time.left
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        role: row.state === "current" ? "bodyStrong" : "body"
        color: row.state === "done" ? Theme.onSurfaceVariant : row.fg
        elide: Text.ElideRight
        text: Music.hidden ? "Chapter " + (row.number + 1) : (row.state === "todo" ? "" : (row.number + 1) + "  ") + (row.chapter?.title || "Chapter " + (row.number + 1))
    }
    // How far into the current chapter.
    Rectangle {
        id: bar
        visible: row.state === "current" && row.width > MusicLook.panel
        anchors.right: time.left
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        width: MusicLook.chapterBar
        height: Look.mediaTrack - 1
        radius: height / 2
        color: Theme.surfaceContainerHighest

        Rectangle {
            width: parent.width * (row.length > 0 ? row.pos / row.length : 0)
            height: parent.height
            radius: parent.radius
            color: Theme.primary
        }
    }
    Label {
        id: time
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        role: "bodySmall"
        tabular: true
        color: row.state === "current" ? Theme.primary : Theme.onSurfaceVariant
        text: row.state === "current" ? Music.fmt(row.length - row.pos) + " left" : Music.fmt(row.length)
    }
}
