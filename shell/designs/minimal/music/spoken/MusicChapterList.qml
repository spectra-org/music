pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// A book's chapters: the Chapters tab of now playing (the
// playing book's) and the book page (`interactive: false`, inside its
// scroll). Heard ones checked, the playing one marked; the current one is
// kept in view in the tab.
//   chapters: [{title, start, end}]; bookId; position (where the book is
//   when it is not the one playing); interactive
ListView {
    id: root

    property var chapters: Music.spoken.chapters
    property string bookId: Music.track?.id ?? ""
    property real position: 0

    readonly property bool playing: Music.sameId(bookId, Music.track?.id ?? "")
    readonly property int at: playing ? Music.spoken.chapterIndex : S.chapterAt(chapters, position)

    clip: interactive
    spacing: Look.space.xs / 2
    boundsBehavior: Flickable.StopAtBounds
    implicitHeight: contentHeight
    model: chapters
    function follow(): void {
        if (interactive && at >= 0)
            positionViewAtIndex(at, ListView.Center);
    }
    onAtChanged: follow()
    onCountChanged: Qt.callLater(follow)
    onHeightChanged: Qt.callLater(follow)

    WheelScroll {
        view: root
    }

    delegate: MusicChapterRow {
        required property var modelData
        required property int index
        width: root.width
        chapter: modelData
        number: index
        state: index < root.at ? "done" : index === root.at && root.playing ? "current" : "todo"
        onClicked: {
            if (root.playing)
                Music.chapterJump(index);
            else
                Music.playSpoken(root.bookId);
        }
    }
}
