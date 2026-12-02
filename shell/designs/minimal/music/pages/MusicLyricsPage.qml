import QtQuick
import "../../../../modules/music"
import "../.."
import ".."

// Lyrics as a page (lyrics look "full" in the wide app, or a page in the
// navigation): the track as a row and its lyrics filling the content;
// back returns to the page before. Seek and controls stay in the panel or
// bar when one is there.
//   app: the MusicApp
MusicLyricsFull {
    id: root

    controls: app?.hasPlayerControls !== true
    onCloseRequested: {
        if (!root.app.router.back())
            root.app.router.tab("home", null);
    }
}
