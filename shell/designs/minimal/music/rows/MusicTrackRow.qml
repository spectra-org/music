import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A track row in the music library (album page and queue): the
// number (the playing one an equaliser glyph, hover a play glyph) or a
// thumbnail, the title (and the artist under it), a star when starred,
// on hover the star and a menu button (or a remove button), the duration.
// The playing row is tinted with its title in primary. Keyboard: Tab or
// Up/Down move between rows, Enter activates, Shift+Enter play next,
// Ctrl+Enter add to queue, the menu key or Shift+F10 opens the menu;
// with `handle`, Alt+Up/Down move the row; with `removable`, Delete
// removes it.
//   track:     the track
//   number:    shown before the title (0 = none; with `thumb` none)
//   numberText: shown instead of `number` when set ("1-01")
//   numberWidth: the number column's width
//   current:   the playing entry
//   thumb:     a cover thumbnail instead of the number
//   showArtist: the artist under the title
//   showAlbum: the album after it (artist · album)
//   showDuration: the length at the end (default on)
//   handle:    a drag handle at the start (the queue moves the row)
//   indent:    the handle's room without a handle (autoplay's suggestions
//              line up with the queue above them)
//   removable: hover shows a remove button instead of the menu button
//   dpr:       device pixel ratio
//   activated(), menuRequested(item anchor), removeRequested(),
//   playNextRequested(), queueRequested(), moveRequested(dir: -1 | 1)
//   handleArea: (read) the handle's MouseArea (drag)
ListRow {
    id: row

    property var track: null
    property int number: 0
    property string numberText: ""
    property real numberWidth: Look.control.sm
    property bool current: false
    property bool thumb: false
    property bool showArtist: false
    property bool showAlbum: false
    property bool showDuration: true
    property bool handle: false
    property bool indent: false
    readonly property bool handleRoom: handle || indent
    property bool removable: false
    property real dpr: 1
    readonly property alias handleArea: grip

    signal activated
    signal menuRequested(Item anchor)
    signal removeRequested
    signal playNextRequested
    signal queueRequested
    signal moveRequested(int dir)

    readonly property bool hot: hovered || hoverAll.hovered || activeFocus
    readonly property bool starred: Music.isStarred(track)

    height: Look.control.lg
    radius: Look.radiusNormal
    selected: current
    activeFocusOnTab: true
    Accessible.name: track?.title ?? ""
    onClicked: row.activated()

    Keys.onPressed: e => {
        const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter;
        if (enter && (e.modifiers & Qt.ShiftModifier))
            row.playNextRequested();
        else if (enter && (e.modifiers & Qt.ControlModifier))
            row.queueRequested();
        else if (enter)
            row.activated();
        else if (e.key === Qt.Key_Menu || (e.key === Qt.Key_F10 && (e.modifiers & Qt.ShiftModifier)))
            row.menuRequested(more);
        else if (e.key === Qt.Key_Delete && row.removable)
            row.removeRequested();
        else if (row.handle && (e.modifiers & Qt.AltModifier) && (e.key === Qt.Key_Up || e.key === Qt.Key_Down))
            row.moveRequested(e.key === Qt.Key_Up ? -1 : 1);
        else if (e.key === Qt.Key_Down || e.key === Qt.Key_Up) {
            const n = row.nextItemInFocusChain(e.key === Qt.Key_Down);
            if (n)
                n.forceActiveFocus();
        } else
            return;
        e.accepted = true;
    }

    HoverHandler {
        id: hoverAll
    }

    SelectionRing {
        radius: row.radius
        shown: row.activeFocus
    }

    // Right-click: the menu.
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: row.menuRequested(more)
    }

    Item {
        id: lead
        x: row.handleRoom ? Look.space.xs : Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        width: (row.handleRoom ? Look.icon.md + Look.space.xs : 0) + (row.thumb ? MusicLook.thumb : row.numberWidth)
        height: MusicLook.thumb

        Icon {
            id: gripIcon
            visible: row.handle
            anchors.verticalCenter: parent.verticalCenter
            name: "drag_indicator"
            size: Look.icon.md
            color: Theme.outline

            MouseArea {
                id: grip
                anchors.fill: parent
                anchors.margins: -Look.space.xs
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                preventStealing: true
            }
        }

        MusicCover {
            visible: row.thumb
            x: row.handleRoom ? Look.icon.md + Look.space.xs : 0
            width: MusicLook.thumb
            height: MusicLook.thumb
            item: row.track
            dpr: row.dpr
            radius: Look.radiusSmall
        }

        // Number, equaliser or play glyph.
        Item {
            visible: !row.thumb
            x: row.handleRoom ? Look.icon.md + Look.space.xs : 0
            width: row.numberWidth
            height: parent.height

            Label {
                anchors.centerIn: parent
                visible: !row.current && !row.hot && (row.numberText !== "" || row.number > 0)
                role: "body"
                tabular: true
                color: Theme.outline
                text: row.numberText !== "" ? row.numberText : row.number
            }
            Icon {
                anchors.centerIn: parent
                visible: row.current || row.hot
                name: row.current ? "graphic_eq" : "play_arrow"
                size: Look.icon.md
                filled: true
                color: row.current ? Theme.primary : row.fgVariant
            }
        }
    }

    Column {
        anchors.left: lead.right
        anchors.leftMargin: Look.space.sm
        anchors.right: tail.left
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter

        Label {
            width: parent.width
            role: row.current ? "bodyStrong" : "body"
            color: row.current ? Theme.primary : row.fg
            elide: Text.ElideRight
            text: Music.hidden ? "Hidden" : (row.track?.title || "Unknown title")
        }
        Label {
            visible: (row.showArtist || row.showAlbum) && text !== ""
            width: parent.width
            role: "caption"
            color: row.fgVariant
            elide: Text.ElideRight
            text: Music.hidden ? "" : [row.showArtist ? (row.track?.artist ?? "") : "", row.showAlbum ? (row.track?.album ?? "") : ""].filter(s => s !== "").join(" · ")
        }
    }

    Row {
        id: tail
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            visible: !row.removable && (row.starred || row.hot)
            size: "sm"
            kind: "plain"
            icon: "star"
            iconFilled: row.starred
            contentColor: row.starred ? Theme.yellow : row.fgVariant
            accessibleName: row.starred ? "Unstar" : "Star"
            activeFocusOnTab: false
            onClicked: Music.star(row.track.id, !row.starred, "track")
        }
        IconButton {
            id: more
            anchors.verticalCenter: parent.verticalCenter
            visible: !row.removable && row.hot
            size: "sm"
            kind: "plain"
            icon: "more_vert"
            contentColor: row.fgVariant
            accessibleName: "More"
            activeFocusOnTab: false
            onClicked: row.menuRequested(more)
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            visible: row.removable && row.hot
            size: "sm"
            kind: "plain"
            icon: "close"
            contentColor: row.fgVariant
            accessibleName: "Remove"
            activeFocusOnTab: false
            onClicked: row.removeRequested()
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: row.showDuration
            width: MusicLook.time
            horizontalAlignment: Text.AlignRight
            role: "bodySmall"
            tabular: true
            color: row.fgVariant
            text: Music.fmt(row.track?.duration ?? 0)
        }
    }
}
