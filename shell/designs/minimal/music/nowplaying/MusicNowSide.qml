import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// What lists under now playing: the shown one of `tabs` (chapters, Up
// next or lyrics; nothing without tabs). With `fullLyrics` (lyrics look
// "full", a page of its own) Up next shows here instead of the lyrics.
//   tabs: spoken.js sideTabs; tab: the picked one; fullLyrics; dpr
Item {
    id: root

    property var tabs: []
    property string tab: "queue"
    property bool fullLyrics: false
    property real dpr: 1

    readonly property string shown: tabs.indexOf(tab) >= 0 && !(tab === "lyrics" && fullLyrics) ? tab : (tabs[0] ?? "")

    MusicChapterList {
        anchors.fill: parent
        visible: root.shown === "chapters"
    }
    MusicUpNext {
        anchors.fill: parent
        visible: root.shown === "queue"
        header: false
        dpr: root.dpr
    }
    MusicLyricsView {
        anchors.fill: parent
        visible: root.shown === "lyrics"
        role: "headline"
    }
}
