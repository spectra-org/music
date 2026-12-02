import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// The right panel: with `controls` (now_playing "panel"): cover, title,
// seek, controls, the volume at its end, then the side tabs (spoken.js
// sideTabs: Up next | Lyrics, a book's chapters); without ("bar+panel",
// the bar has them): cover, title, the tabs, and with `panel_head =
// "title"` a "Now playing" header with close on top. Lyrics look "strip"
// puts the strip over the tabs; "full" shows the lyrics as a page in the
// content instead of the tab. Set width and height; the app draws nothing
// behind it.
//   app:      the MusicApp (layout, router, setLayout)
//   controls: "panel" (true) or "bar+panel" (false)
Surface {
    id: root

    property var app: null
    property bool controls: true
    property real dpr: 1

    readonly property string tab: app?.layout.tab ?? "queue"
    readonly property var tabs: S.sideTabs(Music.spoken.media, Music.spoken.chapters.length, app?.layout.spokenPanel ?? "chapters")
    readonly property string lyricsLook: app?.layout.lyrics ?? "cover"
    readonly property int pad: Look.padding

    radius: Look.radiusInside(Look.radiusLarge)
    level: "high"
    bordered: false
    // Dimmed while the page beside it is edited in place.
    opacity: app?.editInPlace ? MusicLook.editDim : 1

    function pickTab(t: string): void {
        if (t === "lyrics" && lyricsLook === "full") {
            app.router.tab("lyrics", null);
            return;
        }
        app.setLayout("tab", t);
    }

    Item {
        id: head
        visible: !root.controls && root.app?.layout.panelHead === "title"
        x: root.pad
        y: root.pad
        width: parent.width - 2 * root.pad
        height: visible ? Look.control.md : 0

        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "title"
            text: "Now playing"
        }
        IconButton {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "close"
            accessibleName: "Close the panel"
            onClicked: root.app.setLayout("panel", false)
        }
    }

    Column {
        id: top
        x: root.pad
        y: head.y + head.height + (head.visible ? Look.space.sm : 0)
        width: parent.width - 2 * root.pad
        spacing: Look.spacing

        MusicCover {
            readonly property real edge: Math.min(parent.width, root.height * MusicLook.panelCoverShare)
            anchors.horizontalCenter: parent.horizontalCenter
            width: edge
            height: edge
            item: Music.track
            dpr: root.dpr
            radius: Look.radiusNormal
        }
        Label {
            visible: Music.track === null
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "body"
            color: Theme.onSurfaceVariant
            text: "Nothing playing"
        }
        MusicNowTitles {
            width: parent.width
            app: root.app
        }
        MusicSeek {
            visible: root.controls && Music.track !== null
            width: parent.width
        }
        MusicControlsRow {
            visible: root.controls && Music.track !== null
            width: parent.width
        }
        MusicLyricsStrip {
            visible: root.lyricsLook === "strip" && Music.track !== null && !Music.spoken.active
            width: parent.width
            onOpened: root.pickTab("lyrics")
        }
        MusicPanelTabs {
            visible: Music.player !== null && root.tabs.length > 1
            width: parent.width
            tabs: root.tabs
            tab: side.shown
            onTabPicked: t => root.pickTab(t)
        }
    }

    MusicNowSide {
        id: side
        anchors.top: top.bottom
        anchors.topMargin: Look.space.sm
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Look.space.sm
        x: root.pad
        width: parent.width - 2 * root.pad
        visible: Music.player !== null
        tabs: root.tabs
        tab: root.tab
        fullLyrics: root.lyricsLook === "full"
        dpr: root.dpr
    }
}
