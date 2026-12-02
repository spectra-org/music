import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// A book's or an episode's state line under its tile: in
// progress a short bar and the time left in the accent, finished
// "Finished · Oct 2026" in green, else "New · 12 h 08 min" or the length,
// quiet. Under the cover, never over the art. Set the width.
//   item: a book or an episode
Item {
    id: root

    property var item: null

    readonly property var line: item?.kind === "book" ? S.bookLine(item, Music.now) : episodeLine(item)

    function episodeLine(e: var): var {
        const st = S.state(e?.progress ?? null);
        return {
            text: S.progressText(e),
            tone: st === "in_progress" ? "accent" : st === "played" ? "done" : "quiet",
            frac: st === "in_progress" ? S.fraction(e.progress) : -1
        };
    }

    implicitHeight: label.implicitHeight
    visible: line.text !== ""

    Rectangle {
        id: bar
        visible: root.line.frac >= 0
        anchors.verticalCenter: parent.verticalCenter
        width: visible ? MusicLook.tileBar : 0
        height: Look.mediaTrack
        radius: height / 2
        color: Theme.surfaceContainerHighest

        Rectangle {
            width: parent.width * Math.max(0, root.line.frac)
            height: parent.height
            radius: parent.radius
            color: Theme.primary
        }
    }
    Label {
        id: label
        anchors.left: bar.right
        anchors.leftMargin: bar.visible ? Look.space.sm : 0
        anchors.right: parent.right
        role: root.line.tone === "accent" ? "label" : "bodySmall"
        color: root.line.tone === "accent" ? Theme.primary : root.line.tone === "done" ? Theme.green : Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: root.line.text
    }
}
