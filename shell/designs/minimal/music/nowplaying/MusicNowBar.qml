import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The player bar under everything (now_playing "bar" and "bar+panel";
// "panel" with its panel hidden): the track on the left (a click opens now
// playing full screen), controls and seek in the middle, lyrics, queue,
// the volume and full screen on the right. "bar": lyrics and queue open
// full screen on that tab; otherwise they show or hide the panel on that
// tab. While the panel shows its tabs are the way there, so the bar has no
// lyrics or queue button then. Set the width.
//   app: the MusicApp
Surface {
    id: root

    property var app: null
    property real dpr: 1

    readonly property bool panelMode: (app?.layout.nowPlaying ?? "bar") !== "bar"
    // Lyrics and queue: not twice beside a shown panel (its tabs have them).
    readonly property bool sideButtons: !panelMode || !(app?.showPanel ?? false)

    function side(tab: string): void {
        const l = app.layout;
        if (!panelMode)
            app.openFull(tab);
        else if (l.panel && l.tab === tab)
            app.setLayout("panel", false);
        else
            app.patchLayout({
                panel: true,
                tab: tab
            });
    }

    height: MusicLook.bar
    radius: Look.radiusInside(Look.radiusLarge)
    level: "high"
    bordered: false

    Item {
        id: left
        x: Look.space.md
        width: Math.min(parent.width * 0.3, Look.fieldWidth)
        height: parent.height

        MouseArea {
            anchors.fill: parent
            enabled: Music.track !== null
            cursorShape: Qt.PointingHandCursor
            onClicked: root.app.openFull(root.app.layout.tab)
        }
        MusicCover {
            id: thumb
            anchors.verticalCenter: parent.verticalCenter
            width: Look.control.lg + Look.space.sm
            height: width
            item: Music.track
            dpr: root.dpr
            radius: Look.radiusSmall
        }
        MusicNowTitles {
            anchors.left: thumb.right
            anchors.leftMargin: Look.space.md
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            app: root.app
            role: "bodyStrong"
        }
    }

    Column {
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * left.width - 2 * Look.space.xl, Look.fieldWidth * 2)
        spacing: Look.space.xs

        MusicControls {
            anchors.horizontalCenter: parent.horizontalCenter
            size: "md"
            balanced: true
        }
        MusicSeek {
            width: parent.width
            inline: true
        }
    }

    Row {
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: root.panelMode && root.app?.layout.panel && root.app?.layout.tab === "lyrics" ? "filled" : "tonal"
            visible: root.sideButtons
            icon: "lyrics"
            opacity: ["synced", "plain", "loading"].includes(MusicLyrics.status) ? 1 : Look.stateLayer.disabled
            accessibleName: "Lyrics"
            onClicked: root.side("lyrics")
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: root.panelMode && root.app?.layout.panel && root.app?.layout.tab === "queue" ? "filled" : "tonal"
            visible: root.sideButtons
            icon: "queue_music"
            accessibleName: "Queue"
            onClicked: root.side("queue")
        }
        MusicVolume {
            anchors.verticalCenter: parent.verticalCenter
            width: Look.mediaVolumeMax
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: "plain"
            icon: "open_in_full"
            accessibleName: "Now playing full screen"
            onClicked: root.app.openFull(root.app.layout.tab)
        }
    }
}
