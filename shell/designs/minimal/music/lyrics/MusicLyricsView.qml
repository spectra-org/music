pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The lyrics of the playing track. Synced: the current line in
// primary, past lines dim (outline), the coming ones in onSurface; the
// view follows, holding the current line about a third from the top; a
// click on a line seeks there; scrolling away stops the follow for
// MusicLook.lyricsPause and shows "Back to current". Plain: a "Not synced"
// tag, every line the same, no follow. None, looking, hidden, off:
// MusicLyricsEmpty. Set width and height.
//   role: the lines' type role (headlineLarge; headline or title in the
//         panel)
//   back: MusicLyricsEmpty's back button label ("" = none)
//   backRequested()
Item {
    id: root

    property string role: "headlineLarge"
    property string back: ""

    signal backRequested

    readonly property bool shows: MusicLyrics.status === "synced" || MusicLyrics.status === "plain"
    readonly property bool synced: MusicLyrics.synced
    readonly property int current: MusicLyrics.index
    property bool following: true

    clip: true

    function targetY(i: int): real {
        const it = lines.itemAt(Math.max(0, i));
        if (!it)
            return 0;
        const y = col.y + it.y + it.height / 2 - flick.height * MusicLook.lyricsAnchor;
        return Math.max(0, Math.min(flick.contentHeight - flick.height, y));
    }
    function follow(animated: bool): void {
        if (!synced || !following || flick.height <= 0)
            return;
        follower.stop();
        if (animated) {
            follower.to = targetY(current);
            follower.start();
        } else
            flick.contentY = targetY(current);
    }
    function backToCurrent(): void {
        pause.stop();
        following = true;
        follow(true);
    }

    onCurrentChanged: follow(true)
    onHeightChanged: follow(false)
    Connections {
        target: MusicLyrics
        function onLinesChanged() {
            root.following = true;
            flick.contentY = 0;
            Qt.callLater(() => root.follow(false));
        }
    }
    Component.onCompleted: Qt.callLater(() => follow(false))

    MusicLyricsEmpty {
        anchors.fill: parent
        visible: !root.shows
        back: root.back
        onBackRequested: root.backRequested()
    }

    Flickable {
        id: flick
        anchors.fill: parent
        visible: root.shows
        contentWidth: width
        contentHeight: col.y + col.height + (root.synced ? height * (1 - MusicLook.lyricsAnchor) : Look.space.lg)
        boundsBehavior: Flickable.StopAtBounds
        onMovementStarted: {
            if (!root.synced)
                return;
            follower.stop();
            root.following = false;
            pause.restart();
        }
        onMovementEnded: {
            if (!root.following)
                pause.restart();
        }

        // A wheel or touchpad scroll stops following, as a drag does.
        WheelScroll {
            view: flick
            onScrolled: {
                if (!root.synced)
                    return;
                follower.stop();
                root.following = false;
                pause.restart();
            }
        }

        LargeAnim {
            id: follower
            target: flick
            property: "contentY"
        }

        Chip {
            id: tag
            visible: !root.synced
            kind: "surface"
            icon: "notes"
            text: "Not synced"
        }

        Column {
            id: col
            y: root.synced ? Look.space.lg : tag.height + Look.space.md
            width: flick.width
            spacing: root.synced ? Look.space.md : Look.space.xs

            Repeater {
                id: lines
                model: MusicLyrics.lines

                Label {
                    id: line
                    required property var modelData
                    required property int index
                    readonly property bool now: root.synced && index === root.current
                    width: col.width
                    role: root.role
                    wrapMode: Text.Wrap
                    // Blank lines of plain lyrics keep their gap.
                    text: modelData.text !== "" ? modelData.text : " "
                    color: !root.synced ? Theme.onSurface : now ? Theme.primary : index < root.current ? Theme.outline : Theme.onSurface
                    Behavior on color {
                        SmallColorAnim {}
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: root.synced && line.modelData.start !== null
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Music.seek(line.modelData.start / 1000);
                            root.backToCurrent();
                        }
                    }
                }
            }
        }
    }

    Timer {
        id: pause
        interval: MusicLook.lyricsPause
        onTriggered: root.backToCurrent()
    }

    Button {
        visible: root.synced && !root.following
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Look.space.md
        size: "sm"
        icon: "my_location"
        text: "Back to current"
        onClicked: root.backToCurrent()
    }
}
