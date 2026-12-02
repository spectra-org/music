pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// What lies over the music app: the edit chips on the panel or bar,
// compact now playing and the queue sheet, wide now playing full screen,
// a section's options, the look menu, the track menu and a spoken
// section's library menu. Fills the app.
//   app:       the MusicApp
//   panelArea: where the panel (or bar) is, for the edit chips
//   lookAt:    the look menu's top-right corner
Item {
    id: root

    property var app: null
    property rect panelArea: Qt.rect(0, 0, 0, 0)
    property point lookAt: Qt.point(0, 0)

    readonly property int pad: Look.padding
    readonly property var optionsSection: (app?.layout.home ?? []).find(s => s.id === app?.optionsFor) ?? null
    // The queue sheet lists a book's chapters instead (spoken.js sideTabs).
    readonly property bool queueSide: S.sideTabs(Music.spoken.media, Music.spoken.chapters.length, app?.layout.spokenPanel ?? "chapters").includes("queue")

    // Edit in place: the panel's chips.
    MusicPanelChips {
        visible: root.app?.editInPlace === true && root.panelArea.width > 0
        x: root.panelArea.x + Look.space.md
        y: root.panelArea.y + Look.space.md
        app: root.app
    }

    // --- Compact: now playing and the queue sheet ---------------------------

    Rectangle {
        visible: root.app?.compact === true && y < root.height
        width: root.width
        height: root.height
        y: root.app?.nowOpen ? 0 : root.height
        color: root.app?.backdrop ?? "transparent"
        radius: Look.radiusLarge
        Behavior on y {
            LargeAnim {}
        }

        MouseArea {
            anchors.fill: parent
        }
        MusicNowBig {
            x: root.pad
            y: root.pad
            width: parent.width - 2 * root.pad
            height: parent.height - 2 * root.pad
            app: root.app
            dpr: root.app?.dpr ?? 1
            onCloseRequested: root.app.nowOpen = false
            onQueueRequested: root.app.queueOpen = true
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: Look.radiusLarge
        color: Theme.scrim
        opacity: root.app?.queueOpen ? MusicLook.scrim : 0
        visible: opacity > 0
        Behavior on opacity {
            SmallAnim {}
        }

        MouseArea {
            anchors.fill: parent
            onClicked: root.app.queueOpen = false
        }
    }
    Surface {
        visible: root.app?.compact === true && y < root.height
        x: root.pad / 2
        width: root.width - root.pad
        height: Math.round(root.height * MusicLook.sheetShare)
        y: root.app?.queueOpen ? root.height - height : root.height
        radius: Look.radiusLarge
        level: "normal"
        floating: true
        Behavior on y {
            LargeAnim {}
        }

        MouseArea {
            anchors.fill: parent
        }
        MusicUpNext {
            visible: root.queueSide
            x: Look.padding
            y: Look.space.lg
            width: parent.width - 2 * Look.padding
            height: parent.height - y - Look.padding
            sheet: true
            dpr: root.app?.dpr ?? 1
            onCloseRequested: root.app.queueOpen = false
        }
        MusicChapterSheet {
            visible: !root.queueSide
            x: Look.padding
            y: Look.space.lg
            width: parent.width - 2 * Look.padding
            height: parent.height - y - Look.padding
            onCloseRequested: root.app.queueOpen = false
        }
    }

    // --- Wide: now playing full screen ---------------------------------------

    Rectangle {
        anchors.fill: parent
        visible: opacity > 0
        opacity: root.app?.compact === false && root.app?.nowOpen ? 1 : 0
        color: root.app?.backdrop ?? "transparent"
        radius: Look.radiusLarge
        Behavior on opacity {
            SmallAnim {}
        }

        MouseArea {
            anchors.fill: parent
        }
        MusicNowFull {
            anchors.fill: parent
            anchors.margins: root.pad
            app: root.app
            tab: root.app?.fullTab ?? "queue"
            dpr: root.app?.dpr ?? 1
            onCloseRequested: root.app.nowOpen = false
            onTabPicked: t => root.app.fullTab = t
        }
    }

    // --- A section's options -------------------------------------------------

    MouseArea {
        anchors.fill: parent
        visible: root.optionsSection !== null && root.app?.editInPlace === true
        onClicked: root.app.optionsFor = ""
    }
    Surface {
        visible: root.optionsSection !== null && root.app?.editInPlace === true
        x: Math.max(root.pad, Math.min(root.width - width - root.pad, (root.app?.optionsAt.x ?? 0) - width / 2))
        y: Math.max(root.pad, Math.min(root.height - height - root.pad, (root.app?.optionsAt.y ?? 0) + Look.space.xs))
        width: MusicLook.optionsWidth + Look.space.xxl
        height: Math.min(root.height - 2 * root.pad, opts.implicitHeight + optsTitle.height + 2 * Look.padding + Look.space.sm)
        radius: Look.radiusNormal
        level: "high"
        floating: true

        MouseArea {
            anchors.fill: parent
        }
        Label {
            id: optsTitle
            x: Look.padding
            y: Look.padding
            role: "title"
            text: "Section options"
        }
        MusicSectionOptions {
            id: opts
            x: Look.padding
            anchors.top: optsTitle.bottom
            anchors.topMargin: Look.space.sm
            width: parent.width - 2 * Look.padding
            app: root.app
            section: root.optionsSection
        }
    }

    // --- The look menu --------------------------------------------------------

    MouseArea {
        anchors.fill: parent
        visible: root.app?.lookOpen === true
        onClicked: root.app.lookOpen = false
    }
    MusicLookMenu {
        visible: root.app?.lookOpen === true
        x: Math.max(root.pad, root.lookAt.x - width)
        y: Math.min(root.lookAt.y, Math.max(root.pad, root.height - height - root.pad))
        app: root.app
    }

    MusicTrackMenu {
        anchors.fill: parent
        app: root.app
    }
    MusicSpaceMenu {
        anchors.fill: parent
        app: root.app
    }
    MusicSpokenMenu {
        anchors.fill: parent
        app: root.app
    }
}
