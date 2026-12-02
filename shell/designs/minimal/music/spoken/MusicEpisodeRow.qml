import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// A podcast episode: one state column
// (a primary dot = new, a ring = in progress, a check = played; with
// `thumb` the show's cover instead), the title, date · length (in
// progress: the time left in the accent and a bar), one line of the
// description (`details`), and one play button (pause while it plays).
// Mark played shows on hover. A played row is dimmed. A click or Enter
// plays it. A right-click, the menu key or the more button (on hover)
// asks for its menu (remove from continue listening, mark finished, not
// started).
//   episode, thumb, details, dpr; menuRequested(anchor)
Item {
    id: root

    property var episode: null
    property bool thumb: false
    property bool details: true
    property real dpr: 1

    signal menuRequested(Item anchor)

    readonly property string state: S.state(episode?.progress ?? null)
    readonly property bool current: Music.sameId(episode?.id ?? "", Music.track?.id ?? "")
    readonly property bool played: state === "played"
    readonly property bool started: state === "in_progress"
    readonly property real duration: (episode?.progress?.duration ?? 0) > 0 ? episode.progress.duration : (episode?.duration ?? 0)

    implicitHeight: Math.max(Look.control.lg, texts.implicitHeight) + 2 * Look.space.sm + Look.space.xs

    ListRow {
        id: row
        anchors.fill: parent
        radius: Look.radiusNormal
        selected: root.current
        activeFocusOnTab: true
        Accessible.name: root.episode?.title ?? ""
        onClicked: root.current ? Music.playPause() : Music.playSpoken(root.episode.id)
        Keys.onReturnPressed: row.clicked()
        Keys.onEnterPressed: row.clicked()
        Keys.onMenuPressed: root.menuRequested(more)

        // Right-click: the menu.
        TapHandler {
            acceptedButtons: Qt.RightButton
            onTapped: root.menuRequested(more)
        }

        SelectionRing {
            radius: row.radius
            shown: row.activeFocus
        }
    }

    MusicCover {
        id: cover
        visible: root.thumb
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        width: visible ? MusicLook.thumb : 0
        height: MusicLook.thumb
        item: root.episode
        dpr: root.dpr
        radius: Look.radiusSmall
        opacity: root.played ? Look.stateLayer.disabled : 1
    }
    // The state column.
    Item {
        id: lead
        visible: !root.thumb
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        width: visible ? Look.control.sm : 0
        height: Look.control.sm

        Icon {
            visible: root.current || root.played
            anchors.centerIn: parent
            name: root.current ? "graphic_eq" : "check"
            size: Look.icon.md
            color: root.current ? Theme.primary : Theme.outline
        }
        Rectangle {
            visible: !root.current && root.state === "new"
            anchors.centerIn: parent
            width: Look.space.sm
            height: width
            radius: width / 2
            color: Theme.primary
        }
        Rectangle {
            visible: !root.current && root.started
            anchors.centerIn: parent
            width: Look.space.md
            height: width
            radius: width / 2
            color: "transparent"
            border.width: Look.stroke.ring
            border.color: Theme.primary
        }
    }

    Column {
        id: texts
        anchors.left: root.thumb ? cover.right : lead.right
        anchors.leftMargin: Look.space.md
        anchors.right: tail.left
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs / 2

        Label {
            width: parent.width
            role: "bodyStrong"
            color: root.current ? Theme.primary : root.played ? Theme.outline : row.fg
            elide: Text.ElideRight
            text: Music.hidden ? "Hidden" : (root.episode?.title ?? "")
        }
        Row {
            width: parent.width
            spacing: Look.space.sm

            Label {
                id: meta
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, parent.width - (bar.visible ? bar.width + parent.spacing : 0))
                role: "bodySmall"
                color: root.played ? Theme.outline : Theme.onSurfaceVariant
                elide: Text.ElideRight
                textFormat: Text.StyledText
                text: {
                    const parts = [root.thumb ? (root.episode?.show ?? "") : "", S.day(root.episode?.published)];
                    const lead = parts.filter(s => s !== "").join(" · ");
                    let tail = "";
                    if (root.started)
                        tail = "<font color=\"" + Theme.primary + "\">" + S.left(root.duration - root.episode.progress.position) + "</font>";
                    else if (root.duration > 0)
                        tail = S.hm(root.duration) + (root.played ? " · played" : "");
                    return [lead, tail].filter(s => s !== "").join(" · ");
                }
            }
            Rectangle {
                id: bar
                visible: root.started
                anchors.verticalCenter: parent.verticalCenter
                width: Look.control.lg * 2.5
                height: Look.space.xs
                radius: height / 2
                color: Theme.surfaceContainerHighest

                Rectangle {
                    width: parent.width * S.fraction(root.episode?.progress ?? null)
                    height: parent.height
                    radius: parent.radius
                    color: Theme.primary
                }
            }
        }
        Label {
            visible: root.details && text !== "" && !Music.hidden
            width: parent.width
            role: "bodySmall"
            color: Theme.outline
            elide: Text.ElideRight
            maximumLineCount: 1
            text: root.episode?.description ?? ""
        }
    }

    Row {
        id: tail
        anchors.right: parent.right
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        IconButton {
            id: mark
            opacity: row.hovered || row.activeFocus || mark.hovered || more.hovered ? 1 : 0
            enabled: opacity > 0
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: "plain"
            icon: root.played ? "remove_done" : "done"
            accessibleName: root.played ? "Mark as not played" : "Mark as played"
            onClicked: Music.markPlayed(root.episode.id, !root.played, null)
        }
        IconButton {
            id: more
            opacity: mark.opacity
            enabled: opacity > 0
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: "plain"
            icon: "more_vert"
            accessibleName: "More"
            activeFocusOnTab: false
            onClicked: root.menuRequested(more)
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            kind: root.current ? "filled" : "tonal"
            icon: root.current && Music.playing ? "pause" : root.played ? "replay" : "play_arrow"
            accessibleName: root.current && Music.playing ? "Pause" : "Play"
            onClicked: row.clicked()
        }
    }
}
