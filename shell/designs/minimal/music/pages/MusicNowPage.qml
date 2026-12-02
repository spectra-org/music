import QtQuick
import "../../../../modules/music"
import "../.."
import ".."

// Now playing as a page: MusicNowFull without its close button, its
// tab kept in the layout.
//   app: the MusicApp
MusicNowFull {
    id: root

    closable: false
    tab: app?.layout.tab ?? "queue"
    onTabPicked: t => root.app.setLayout("tab", t)
}
