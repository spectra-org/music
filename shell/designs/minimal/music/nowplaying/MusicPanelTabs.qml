import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The now-playing tabs, as spoken.js sideTabs gives them: Up next (with
// the count, music) | Lyrics, or Chapters (with the count) | Up next. Set
// the width.
//   tabs:   ["queue" | "lyrics" | "chapters"], in order
//   tab:    the shown one
//   tabPicked(tab)
Segmented {
    id: root

    property var tabs: ["queue", "lyrics"]
    property string tab: "queue"

    signal tabPicked(string tab)

    readonly property var info: ({
            chapters: {
                icon: "format_list_numbered",
                text: "Chapters · " + Music.spoken.chapters.length
            },
            queue: {
                icon: "queue_music",
                text: tabs[0] === "queue" ? "Up next · " + Music.upCount : "Up next"
            },
            lyrics: {
                icon: "lyrics",
                text: "Lyrics"
            }
        })

    equal: true
    interactive: true
    track: Theme.surfaceContainer
    options: tabs.map(t => info[t])
    current: Math.max(0, tabs.indexOf(tab))
    onPicked: i => root.tabPicked(root.tabs[i])
}
