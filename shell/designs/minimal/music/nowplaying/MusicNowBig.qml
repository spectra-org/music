import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// Now playing in the compact app: a header (close, "Playing from
// <album>", lyrics), the big cover, title and star, artist · album, seek,
// the controls with the volume at their end, and up next with the queue
// button at the bottom (a book: its chapter and chapters; an episode:
// nothing). Lyrics by the layout's look: "cover" turns the
// cover into a lyrics card of the same size (remembered while it stays
// open); "full" opens the full lyrics view over all of it; "strip" sits
// under the controls (its click opens the full view). Set width and height.
//   app: the MusicApp
//   closeRequested(), queueRequested()
Item {
    id: root

    property var app: null
    property real dpr: 1
    // Lyrics card / full view open (the app's, remembered).
    readonly property bool lyricsOpen: app?.lyricsOpen === true

    signal closeRequested
    signal queueRequested

    readonly property var track: Music.track
    readonly property var nextTrack: Music.upNext[0] ?? null
    readonly property string look: app?.layout.lyrics ?? "cover"
    readonly property bool hasLyrics: ["synced", "plain", "loading"].includes(MusicLyrics.status)
    // The foot: up next with the queue, or a book's chapter with its
    // chapters; none for an episode without chapters.
    readonly property var tabs: S.sideTabs(Music.spoken.media, Music.spoken.chapters.length, app?.layout.spokenPanel ?? "chapters")
    readonly property bool queueSide: tabs.includes("queue")

    Item {
        id: header
        width: parent.width
        height: Look.control.md

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "keyboard_arrow_down"
            accessibleName: "Close now playing"
            onClicked: root.closeRequested()
        }
        Label {
            anchors.centerIn: parent
            width: parent.width - 2 * Look.control.md - 2 * Look.space.sm
            horizontalAlignment: Text.AlignHCenter
            role: "body"
            color: Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: Music.hidden || !root.track ? "Now playing" : "Playing from " + (root.track.album || "the queue")
        }
        IconButton {
            id: lyricsButton
            visible: root.look !== "strip" && root.track !== null
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            kind: root.lyricsOpen ? "filled" : "plain"
            icon: "lyrics"
            opacity: root.hasLyrics || root.lyricsOpen ? 1 : Look.stateLayer.disabled
            accessibleName: root.lyricsOpen ? "Show the cover" : "Lyrics"
            onClicked: root.app.lyricsOpen = !root.lyricsOpen
        }
    }

    Column {
        id: col
        y: header.height + Look.spacing
        width: parent.width
        spacing: Look.spacing

        Item {
            width: parent.width
            readonly property real edge: Math.max(MusicLook.hero, Math.min(width, root.height - header.height - rest.implicitHeight - foot.height - 4 * Look.spacing))
            height: edge

            MusicCover {
                visible: !(root.lyricsOpen && root.look === "cover")
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.edge
                height: parent.edge
                item: root.track
                dpr: root.dpr
                radius: Look.radiusLarge
            }
            // Look "cover": the cover turned into lyrics.
            Surface {
                visible: root.lyricsOpen && root.look === "cover"
                anchors.fill: parent
                radius: Look.radiusLarge
                level: "high"
                bordered: false

                MusicLyricsView {
                    anchors.fill: parent
                    anchors.margins: Look.space.xl
                    back: "Back to the cover"
                    onBackRequested: root.app.lyricsOpen = false
                }
            }
        }

        Column {
            id: rest
            width: parent.width
            spacing: Look.spacing

            Label {
                visible: root.track === null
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
                visible: root.track !== null
                width: parent.width
            }
            MusicControlsRow {
                visible: root.track !== null
                width: parent.width
            }
            MusicLyricsStrip {
                visible: root.look === "strip" && root.track !== null
                width: parent.width
                onOpened: root.app.lyricsOpen = true
            }
        }
    }

    Surface {
        id: foot
        visible: root.tabs.length > 0
        anchors.bottom: parent.bottom
        width: parent.width
        height: visible ? Look.control.lg + Look.space.md : 0
        radius: Look.radiusNormal
        level: "high"
        bordered: false

        MusicCover {
            id: nextThumb
            x: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            width: MusicLook.thumb
            height: MusicLook.thumb
            item: root.queueSide ? root.nextTrack : root.track
            dpr: root.dpr
            radius: Look.radiusSmall
        }
        Column {
            anchors.left: nextThumb.right
            anchors.leftMargin: Look.space.md
            anchors.right: queueChip.left
            anchors.rightMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter

            Label {
                role: "caption"
                color: Theme.onSurfaceVariant
                text: root.queueSide ? "Up next" : "Chapter"
            }
            Label {
                width: parent.width
                role: "bodyStrong"
                elide: Text.ElideRight
                text: !root.queueSide ? Music.spoken.chapterTitle : root.nextTrack === null ? "Nothing" : Music.hidden ? "Hidden" : (root.nextTrack.title || "Unknown title")
            }
        }
        Button {
            id: queueChip
            anchors.right: parent.right
            anchors.rightMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: "tonal"
            icon: root.queueSide ? "queue_music" : "format_list_numbered"
            text: root.queueSide ? "Queue · " + Music.upCount : "Chapters · " + Music.spoken.chapters.length
            onClicked: root.queueRequested()
        }
    }

    // Look "full" (and the strip's click): the full lyrics view over all of it.
    Rectangle {
        visible: root.lyricsOpen && root.look !== "cover"
        anchors.fill: parent
        color: root.app?.backdrop ?? Look.surfaceColor("normal")

        MouseArea {
            anchors.fill: parent
        }
        MusicLyricsFull {
            anchors.fill: parent
            app: root.app
            dpr: root.dpr
            onCloseRequested: root.app.lyricsOpen = false
        }
    }
}
