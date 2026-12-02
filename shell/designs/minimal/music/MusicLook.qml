pragma Singleton

import Quickshell
import QtQuick
import ".."

// The music app's sizes, on Look's scale (mockups Music.dc.html,
// MusicApp.dc.html, MusicLyrics.dc.html). Below `narrow` the app takes
// the compact layout.
Singleton {
    readonly property var floatSize: ({
            w: 1760,
            h: 1040
        })
    readonly property real floatShare: 0.8
    readonly property var windowMin: ({
            w: 400,
            h: 480
        })
    readonly property var drawer: ({
            w: 560,
            h: 880
        })
    readonly property int drawerShort: 600
    readonly property int dockWidth: 560
    readonly property var widget: ({
            w: 560,
            h: 880
        })

    readonly property int narrow: 900
    readonly property int sidebar: 240
    // The header's controls: every button there is this Look.control size,
    // the search field's (a FieldFrame is Look.control.lg).
    readonly property string headerSize: "lg"
    // The accounts manager: the list column, the detail's key column, and
    // below this width list and detail are two steps.
    readonly property int accountList: 240
    readonly property int accountKey: 96
    readonly property int accountsNarrow: 600
    // Narrower windows show the sidebar as the rail.
    readonly property int sidebarMin: 1200
    readonly property int rail: Look.control.lg + 2 * Look.space.xs
    readonly property int panel: 360
    readonly property int bar: 80
    readonly property int editSheet: 420
    readonly property int bottomBar: Look.control.lg + Look.space.lg
    // The panel's cover: at most this share of its height.
    readonly property real panelCoverShare: 0.42

    readonly property var shelfCover: ({
            s: 104,
            m: 140,
            l: 184
        })
    readonly property var gridCover: ({
            s: 120,
            m: 164,
            l: 220
        })
    // A Home grid section's smallest cover.
    readonly property var sectionGrid: ({
            s: 92,
            m: 108,
            l: 140
        })
    readonly property int hero: 160
    // The playlist-hero section's card at M (the cover fills it inside).
    readonly property int heroCard: 180
    // A show's cover on its page, as big as the album page's.
    readonly property int heroLarge: 220
    // A spoken item without art: its palette role at this share over
    // surfaceContainerHigh. A book tile's short progress bar, a series'
    // stacked covers (each this share of the tile), the finished badge; the
    // hero's progress bar, the series bar, the chapter bar.
    readonly property real artTint: 0.28
    readonly property int tileBar: 44
    readonly property real stackShare: 0.76
    readonly property real stackDim: 0.35
    readonly property int badge: 28
    readonly property int heroBar: 240
    readonly property int seriesBar: 60
    readonly property int chapterBar: 90
    // Edit in place: the panel beside the page is dimmed.
    readonly property real editDim: 0.55
    // Autoplay's suggestions in the queue until hovered or focused.
    readonly property real autoDim: 0.6
    readonly property int thumb: Look.control.md
    readonly property int mini: 64
    readonly property real sheetShare: 0.9
    readonly property real scrim: 0.4
    readonly property int time: 52
    // Lyrics: the strip's height, how long the view waits after a scroll
    // before it follows again, where the current line sits.
    readonly property int lyricsStrip: 96
    readonly property int lyricsPause: 4000
    readonly property real lyricsAnchor: 1 / 3
    // Menus and popovers inside the app.
    readonly property int menuWidth: 280
    readonly property int optionsWidth: 300
    // The keys cheat sheet: one group column.
    readonly property int keyColumn: 320
}
