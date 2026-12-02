import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/spoken.js" as S

// A series or a collection in its grid: the first three covers
// stacked (MusicStack, a placeholder without art), the name, the author
// (of the front book), a segment per book and "1 of 4 finished" (green
// once all are). Hover and the keyboard selection as MusicTile. Set `size`.
//   item: a series or a collection; covers: its stacked items; size;
//   selected; dpr; opened()
Item {
    id: root

    property var item: null
    property var covers: []
    property int size: MusicLook.gridCover.m
    property bool selected: false
    property real dpr: 1

    signal opened

    readonly property bool marked: selected && Music.keyNav
    readonly property bool done: (item?.books ?? 0) > 0 && (item?.finished ?? 0) >= item.books
    readonly property string author: item?.kind === "series" ? ((covers[0]?.authors ?? [])[0] ?? "") : item?.playlist ? "Playlist" : "Collection"

    width: size
    height: size + Look.space.sm + name.implicitHeight + Look.space.xs / 2 + sub.implicitHeight + Look.space.xs + segs.height + Look.space.xs + line.implicitHeight
    Accessible.role: Accessible.Button
    Accessible.name: item?.name ?? ""
    Accessible.onPressAction: root.opened()

    MusicStack {
        id: stack
        width: root.size
        items: root.covers
        dpr: root.dpr
        opacity: root.done ? 1 - MusicLook.stackDim : 1
    }
    Rectangle {
        width: root.size
        height: root.size
        radius: Look.radiusNormal
        color: Theme.onSurface
        opacity: root.marked ? Look.stateLayer.press : mouse.containsMouse ? Look.stateLayer.hover : 0

        SelectionRing {
            radius: parent.radius
            shown: root.marked
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onPositionChanged: Music.keyNav = false
        onClicked: root.opened()
    }
    Label {
        id: name
        y: root.size + Look.space.sm
        width: root.width
        role: "bodyStrong"
        color: root.done ? Theme.onSurfaceVariant : Theme.onSurface
        elide: Text.ElideRight
        text: root.item?.name ?? ""
    }
    Label {
        id: sub
        anchors.top: name.bottom
        anchors.topMargin: Look.space.xs / 2
        width: root.width
        role: "bodySmall"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: root.author
    }
    MusicSegments {
        id: segs
        anchors.top: sub.bottom
        anchors.topMargin: Look.space.xs
        width: root.width
        books: root.item?.books ?? 0
        finished: root.item?.finished ?? 0
        inProgress: root.item?.in_progress ?? 0
    }
    Label {
        id: line
        anchors.top: segs.bottom
        anchors.topMargin: Look.space.xs
        width: root.width
        role: "bodySmall"
        color: root.done ? Theme.green : Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: S.groupState(root.item)
    }
}
