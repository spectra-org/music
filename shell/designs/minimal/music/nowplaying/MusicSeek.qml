import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Seek for the own player: the thin track (the media widget's) with the
// elapsed and total times under it, or beside it (`inline`, the player
// bar). Press or drag shows the target; the release seeks, and the target
// stays shown until the player reports it (or 1.5 s). A book with
// chapters: the seek covers the chapter (elapsed and what is left of it),
// the book's line under it (not inline). Set the width.
Item {
    id: root

    property bool inline: false
    property real target: -1
    readonly property bool chapterMode: Music.spoken.book && Music.spoken.chapter !== null
    readonly property real base: chapterMode ? Music.spoken.chapterStart : 0
    readonly property real span: chapterMode ? Music.spoken.chapterLength : Music.duration
    readonly property real frac: target >= 0 ? target : span > 0 ? Math.max(0, Math.min(1, (Music.position - base) / span)) : 0
    readonly property int timeWidth: MusicLook.time - Look.space.md

    implicitHeight: inline ? Math.max(bar.height, elapsed.implicitHeight) : bar.height + Look.space.xs + elapsed.implicitHeight + (book.visible ? Look.space.sm + book.implicitHeight : 0)

    Slider {
        id: bar
        x: root.inline ? root.timeWidth + Look.space.sm : 0
        width: root.inline ? parent.width - 2 * x : parent.width
        y: root.inline ? (parent.height - height) / 2 : 0
        height: Look.mediaSeekHeight
        orientation: Qt.Horizontal
        thickness: Look.mediaTrack
        interactive: root.span > 0
        value: root.frac
        onMoved: v => {
            hold.stop();
            root.target = v;
        }
        onPressedChanged: {
            if (!pressed && root.target >= 0) {
                Music.seek(root.base + root.target * root.span);
                hold.restart();
            }
        }
    }
    Timer {
        id: hold
        interval: 1500
        onTriggered: root.target = -1
    }
    Connections {
        target: Music
        function onPlayerChanged() {
            if (!bar.pressed && hold.running) {
                hold.stop();
                root.target = -1;
            }
        }
    }

    Label {
        id: elapsed
        y: root.inline ? (parent.height - height) / 2 : bar.height + Look.space.xs
        width: root.inline ? root.timeWidth : implicitWidth
        horizontalAlignment: root.inline ? Text.AlignRight : Text.AlignLeft
        role: "caption"
        tabular: true
        color: Theme.onSurfaceVariant
        text: Music.fmt(root.frac * root.span)
    }
    Label {
        anchors.right: parent.right
        y: elapsed.y
        width: root.inline ? root.timeWidth : implicitWidth
        role: "caption"
        tabular: true
        color: Theme.onSurfaceVariant
        text: root.chapterMode ? "−" + Music.fmt(root.span - root.frac * root.span) : Music.fmt(Music.duration)
    }
    MusicBookLine {
        id: book
        visible: root.chapterMode && !root.inline
        y: elapsed.y + elapsed.height + Look.space.sm
        width: parent.width
    }
}
