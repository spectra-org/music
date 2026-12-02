pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Up next in the own player's queue: a header (the
// count and length, shuffle, repeat, autoplay, clear; in the sheet also
// close), now playing (sheet only), then up next, then autoplay's
// suggestions under an "Autoplay" divider: dimmed, playable and
// removable, never dragged (without a header the divider carries the
// autoplay switch). Rows drag by their handle (a line shows where it
// lands) or move with Alt+Up/Down, × removes, a click jumps there. Set
// width and height.
//   sheet: the narrow library's sheet (title "Queue", now playing, close);
//          else the wide library's column part (title "Up next")
//   closable: the sheet's close button (the Queue page has none)
//   header: the head line (title, count, clear; off under the panel's tabs)
//   dpr:   device pixel ratio
//   closeRequested()
Item {
    id: root

    property bool sheet: false
    property bool header: true
    property bool closable: true
    property real dpr: 1

    signal closeRequested

    readonly property var upNext: Music.upNext
    readonly property int base: Music.queueIndex + 1
    // Autoplay's suggestions come last: the queued ones before them.
    readonly property int autoAt: {
        const i = upNext.findIndex(t => t.auto === true);
        return i < 0 ? upNext.length : i;
    }
    readonly property var queued: upNext.slice(0, autoAt)
    readonly property var suggested: upNext.slice(autoAt)
    // No header (the panel): the divider carries the autoplay switch.
    readonly property bool switchHere: !header && !sheet
    readonly property real upLength: queued.reduce((s, t) => s + (t.duration ?? 0), 0)

    // Drag: the row's index in up next and where it would land (-1: none).
    property int dragFrom: -1
    property int dragTo: -1
    // Delete on a row: the row now at its place takes the focus.
    property int refocus: -1

    function focusFirst(): void {
        list.currentIndex = 0;
        list.forceActiveFocus();
    }

    Item {
        id: head
        visible: root.header || root.sheet
        width: parent.width
        height: visible ? Look.control.md : 0

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.sm

            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: root.sheet ? "headline" : "label"
                color: root.sheet ? Theme.onSurface : Theme.onSurfaceVariant
                text: root.sheet ? "Queue" : "UP NEXT"
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "caption"
                color: Theme.onSurfaceVariant
                text: root.queued.length + (root.sheet ? " up next · " + Music.fmtLong(root.upLength) : " tracks")
            }
        }
        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.xs

            IconButton {
                visible: root.sheet
                size: "sm"
                kind: Music.shuffle ? "filled" : "tonal"
                icon: "shuffle"
                accessibleName: "Shuffle"
                onClicked: Music.setShuffle(!Music.shuffle)
            }
            IconButton {
                visible: root.sheet
                size: "sm"
                kind: Music.repeat !== "off" ? "filled" : "tonal"
                icon: Music.repeat === "one" ? "repeat_one" : "repeat"
                accessibleName: "Repeat: " + Music.repeat
                onClicked: Music.cycleRepeat()
            }
            IconButton {
                size: "sm"
                kind: Music.autoplay ? "filled" : root.sheet ? "tonal" : "plain"
                icon: "autoplay"
                accessibleName: "Autoplay: " + (Music.autoplay ? "on" : "off")
                onClicked: Music.setAutoplay(!Music.autoplay)
            }
            IconButton {
                size: "sm"
                kind: root.sheet ? "tonal" : "plain"
                icon: "clear_all"
                accessibleName: "Clear the queue"
                enabled: root.upNext.length > 0
                onClicked: Music.queueClear()
            }
            IconButton {
                visible: root.sheet && root.closable
                size: "sm"
                kind: "tonal"
                icon: "close"
                accessibleName: "Close the queue"
                onClicked: root.closeRequested()
            }
        }
    }

    Column {
        id: nowBlock
        visible: root.sheet && Music.track !== null
        anchors.top: head.bottom
        anchors.topMargin: Look.space.sm
        width: parent.width
        spacing: Look.space.xs

        Label {
            x: Look.space.sm
            role: "caption"
            color: Theme.onSurfaceVariant
            text: "NOW PLAYING"
        }
        MusicTrackRow {
            width: parent.width
            track: Music.track
            current: true
            thumb: true
            showArtist: true
            dpr: root.dpr
            activeFocusOnTab: false
        }
        Label {
            x: Look.space.sm
            topPadding: Look.space.xs
            role: "caption"
            color: Theme.onSurfaceVariant
            text: "UP NEXT"
        }
    }

    Label {
        id: none
        visible: root.upNext.length === 0
        anchors.top: nowBlock.visible ? nowBlock.bottom : head.bottom
        anchors.topMargin: Look.space.md
        x: Look.space.sm
        role: "body"
        color: Theme.onSurfaceVariant
        text: "Nothing up next"
    }

    ListView {
        id: list
        anchors.top: none.visible ? none.bottom : nowBlock.visible ? nowBlock.bottom : head.bottom
        anchors.topMargin: Look.space.xs
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        spacing: Look.space.xs / 2
        boundsBehavior: Flickable.StopAtBounds
        interactive: root.dragFrom < 0
        model: root.queued
        keyNavigationEnabled: false
        onCountChanged: {
            if (root.refocus < 0)
                return;
            const i = Math.min(root.refocus, count - 1);
            root.refocus = -1;
            if (i >= 0)
                Qt.callLater(() => list.itemAtIndex(i)?.forceActiveFocus());
        }

        readonly property real step: Look.control.lg + spacing

        WheelScroll {
            view: list
        }

        delegate: MusicTrackRow {
            id: qrow
            required property var modelData
            required property int index

            width: list.width
            track: modelData
            thumb: true
            showArtist: true
            handle: true
            removable: true
            dpr: root.dpr
            opacity: root.dragFrom === index ? Look.stateLayer.disabled : 1
            onActivated: Music.jump(root.base + index)
            onRemoveRequested: {
                if (qrow.activeFocus)
                    root.refocus = index;
                Music.queueRemove(root.base + index);
            }
            onMoveRequested: dir => {
                const to = Math.max(0, Math.min(root.queued.length - 1, index + dir));
                Music.queueMove(root.base + index, root.base + to);
            }

            Connections {
                target: qrow.handleArea
                function onPressed() {
                    root.dragFrom = qrow.index;
                    root.dragTo = qrow.index;
                }
                function onPositionChanged(m) {
                    if (root.dragFrom < 0)
                        return;
                    const p = qrow.handleArea.mapToItem(list.contentItem, m.x, m.y);
                    root.dragTo = Math.max(0, Math.min(root.queued.length - 1, Math.floor(p.y / list.step)));
                }
                function onReleased() {
                    if (root.dragFrom >= 0 && root.dragTo >= 0)
                        Music.queueMove(root.base + root.dragFrom, root.base + root.dragTo);
                    root.dragFrom = -1;
                    root.dragTo = -1;
                }
                function onCanceled() {
                    root.dragFrom = -1;
                    root.dragTo = -1;
                }
            }
        }

        // Autoplay's suggestions under their divider.
        footer: Column {
            width: list.width
            spacing: list.spacing

            MusicAutoplayHead {
                width: parent.width
                visible: !Music.spoken.active && (root.suggested.length > 0 || root.switchHere)
                toggle: root.switchHere
            }
            Repeater {
                model: root.suggested

                MusicTrackRow {
                    id: srow
                    required property var modelData
                    required property int index

                    width: list.width
                    track: modelData
                    thumb: true
                    showArtist: true
                    indent: true
                    removable: true
                    dpr: root.dpr
                    opacity: srow.hot ? 1 : MusicLook.autoDim
                    onActivated: Music.jump(root.base + root.autoAt + index)
                    onRemoveRequested: Music.queueRemove(root.base + root.autoAt + index)
                }
            }
        }

        // Where the dragged row lands.
        Rectangle {
            visible: root.dragFrom >= 0 && root.dragTo !== root.dragFrom
            parent: list.contentItem
            x: Look.space.sm
            y: (root.dragTo + (root.dragTo > root.dragFrom ? 1 : 0)) * list.step - height / 2 - list.spacing / 2
            width: list.width - 2 * Look.space.sm
            height: Look.stroke.ring
            radius: height / 2
            color: Theme.primary
        }
    }
}
