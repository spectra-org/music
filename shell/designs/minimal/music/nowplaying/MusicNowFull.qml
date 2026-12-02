import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// Now playing over the whole window (now_playing "bar"'s full screen, and
// the Now playing page): a header (close, "Playing from …"), the big
// cover on the left, on the right title, seek, controls (the volume at
// their end) and the side tabs (spoken.js sideTabs: Up next | Lyrics, a
// book's chapters). Look "strip" adds the strip over the tabs. Set width
// and height.
//   app:      the MusicApp
//   closable: the header's close button (the overlay; the page has none)
//   tab:      the picked tab (queue | lyrics | chapters)
//   closeRequested(), tabPicked(tab)
Item {
    id: root

    property var app: null
    property bool closable: true
    property string tab: "queue"
    property real dpr: 1

    signal closeRequested
    signal tabPicked(string tab)

    readonly property var track: Music.track
    readonly property string lyricsLook: app?.layout.lyrics ?? "cover"
    readonly property var tabs: S.sideTabs(Music.spoken.media, Music.spoken.chapters.length, app?.layout.spokenPanel ?? "chapters")

    Item {
        id: header
        width: parent.width
        height: Look.control.md

        IconButton {
            visible: root.closable
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "keyboard_arrow_down"
            accessibleName: "Close now playing"
            onClicked: root.closeRequested()
        }
        Label {
            anchors.centerIn: parent
            width: parent.width - 2 * Look.control.md
            horizontalAlignment: Text.AlignHCenter
            role: "body"
            color: Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: Music.hidden || !root.track ? "Now playing" : "Playing from " + (root.track.album || "the queue")
        }
    }

    MusicCover {
        id: cover
        readonly property real edge: Math.max(0, Math.min(root.height - header.height - 2 * Look.space.xl, (root.width - Look.space.xxl) * 0.5))
        x: Look.space.xl
        y: header.height + Look.space.xl
        width: edge
        height: edge
        item: root.track
        dpr: root.dpr
        radius: Look.radiusLarge
    }

    Column {
        id: side
        anchors.left: cover.right
        anchors.leftMargin: Look.space.xxl
        anchors.right: parent.right
        anchors.rightMargin: Look.space.xl
        y: cover.y
        spacing: Look.spacing

        Label {
            visible: root.track === null
            role: "title"
            color: Theme.onSurfaceVariant
            text: "Nothing playing"
        }
        MusicNowTitles {
            width: parent.width
            app: root.app
        }
        MusicSeek {
            visible: root.track !== null
            width: parent.width
        }
        MusicControlsRow {
            visible: root.track !== null
            width: parent.width
        }
        MusicLyricsStrip {
            visible: root.lyricsLook === "strip" && root.track !== null
            width: parent.width
            onOpened: root.tabPicked("lyrics")
        }
        MusicPanelTabs {
            visible: Music.player !== null && root.tabs.length > 1
            width: parent.width
            tabs: root.tabs
            tab: list.shown
            onTabPicked: t => root.tabPicked(t)
        }
    }

    MusicNowSide {
        id: list
        anchors.left: side.left
        anchors.right: side.right
        anchors.top: side.bottom
        anchors.topMargin: Look.space.sm
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Look.space.lg
        visible: Music.player !== null
        tabs: root.tabs
        tab: root.tab
        dpr: root.dpr
    }
}
