import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// nav "tabs": the shown pages as a tab pill across the content (Search is
// the header's button); they share the width (equal segments, icons left
// out where they don't fit). Set the width.
//   app: the MusicApp
Segmented {
    id: root

    property var app: null

    readonly property var pages: (app?.layout.pages ?? []).filter(p => p.shown && p.id !== "search").map(p => p.id)

    equal: true
    interactive: true
    options: pages.map(id => ({
                icon: MusicLayout.pageIcon(id),
                text: MusicLayout.pageText(id)
            }))
    current: pages.indexOf(app?.router.tabView ?? "home")
    onPicked: i => root.app.router.tab(root.pages[i], null)
}
