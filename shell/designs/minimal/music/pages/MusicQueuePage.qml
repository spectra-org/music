import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// Queue: the whole queue as a page (the compact app's Queue slot):
// shuffle, repeat and clear on top, now playing, then up next, dragged by
// the handles. Nothing queued: the empty state. A book or an episode
// (`spoken_panel = "chapters"`): its chapters instead.
Item {
    id: root

    property var app: null
    property real dpr: 1

    readonly property bool queueSide: S.sideTabs(Music.spoken.media, Music.spoken.chapters.length, app?.layout.spokenPanel ?? "chapters").includes("queue")

    function focusFirst(): void {
        if (root.queueSide)
            queue.focusFirst();
    }

    MusicStatus {
        anchors.fill: parent
        visible: Music.player === null
        status: "empty"
    }
    MusicUpNext {
        id: queue
        anchors.fill: parent
        visible: Music.player !== null && root.queueSide
        sheet: true
        closable: false
        dpr: root.dpr
    }
    MusicChapterSheet {
        anchors.fill: parent
        visible: Music.player !== null && !root.queueSide
        closable: false
    }
}
