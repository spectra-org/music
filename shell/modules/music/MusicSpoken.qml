import QtQuick
import "spoken.js" as S

// What plays when it is a book or a podcast episode: its
// kind and skips, the book's chapters (asked for with `book`), the chapter
// at the position and where it is in it and in the book. Data only; Music
// owns one and feeds it.
//   track, position, duration: the player's
//   lister: function(kind, args, cb) (Music.list)
//   cached: function(kind, args) (Music.cached)
QtObject {
    id: root

    property var track: null
    property real position: 0
    property real duration: 0
    property var lister: null
    property var cached: null

    readonly property string media: track?.media ?? "music"
    readonly property bool active: S.spoken(media)
    readonly property bool book: media === "audiobook"
    readonly property var skips: S.skips(media)

    // The book's detail (chapters, progress, series), for the current book.
    property var detail: null
    readonly property var chapters: book ? (detail?.chapters ?? []) : []
    readonly property int chapterIndex: S.chapterAt(chapters, position)
    readonly property var chapter: chapterIndex >= 0 ? chapters[chapterIndex] : null
    readonly property real chapterStart: chapter?.start ?? 0
    readonly property real chapterLength: chapter ? Math.max(0, chapter.end - chapter.start) : 0
    readonly property real chapterPos: Math.max(0, position - chapterStart)
    readonly property real chapterLeft: Math.max(0, chapterLength - chapterPos)
    readonly property real bookFrac: duration > 0 ? Math.min(1, position / duration) : 0
    readonly property real bookLeft: Math.max(0, duration - position)
    // "7 · The Lighthouse Keeper" (the title in now playing).
    readonly property string chapterTitle: chapter ? (chapterIndex + 1) + " · " + (chapter.title || "Chapter " + (chapterIndex + 1)) : ""

    function fetch(): void {
        const id = track?.id ?? "";
        if (track?.media !== "audiobook" || id === "" || lister === null) {
            detail = null;
            return;
        }
        if (detail?.id === id)
            return;
        const c = cached ? cached("book", {
            id: id
        }) : null;
        detail = c?.head ?? null;
        lister("book", {
            id: id
        }, r => {
            if (r.ok && r.head && r.head.id === (root.track?.id ?? ""))
                root.detail = r.head;
        });
    }
    onTrackChanged: Qt.callLater(fetch)
    onListerChanged: Qt.callLater(fetch)
}
