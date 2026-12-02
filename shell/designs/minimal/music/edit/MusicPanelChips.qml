pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The edit chips on the now-playing panel or bar: where now playing
// lives and the panel's tab, the lyrics look; a click steps to the next.
//   app: the MusicApp
Column {
    id: root

    property var app: null

    readonly property var l: app?.layout ?? ({})
    readonly property var nowText: ({
            panel: "Right panel",
            bar: "Bottom bar",
            "bar+panel": "Bar + panel"
        })
    readonly property var lyricsText: ({
            cover: "Cover",
            full: "Full",
            strip: "Strip"
        })

    function next(list: var, v: var): var {
        return list[(list.indexOf(v) + 1) % list.length];
    }

    spacing: Look.space.xs

    component StepChip: Chip {
        id: sc
        signal clicked
        kind: "tonal"
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: sc.clicked()
        }
    }

    StepChip {
        icon: "side_navigation"
        text: "Now playing: " + (root.nowText[root.l.nowPlaying] ?? "") + " ▾"
        onClicked: root.app.patchLayout({
            nowPlaying: root.next(["panel", "bar", "bar+panel"], root.l.nowPlaying),
            panel: true
        })
    }
    StepChip {
        text: "Tab: " + (root.l.tab === "lyrics" ? "Lyrics" : "Up next") + " ▾"
        onClicked: root.app.setLayout("tab", root.l.tab === "lyrics" ? "queue" : "lyrics")
    }
    StepChip {
        icon: "lyrics"
        text: "Lyrics: " + (root.lyricsText[root.l.lyrics] ?? "") + " ▾"
        onClicked: root.app.setLayout("lyrics", root.next(["cover", "full", "strip"], root.l.lyrics))
    }
}
