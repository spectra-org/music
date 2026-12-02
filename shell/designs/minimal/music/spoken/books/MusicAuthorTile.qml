import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/spoken.js" as S

// An author in the Authors grid: the round photo from the
// server, else the initials on primaryContainer; the name and "4 books ·
// 1 in progress" centred under it. Hover and the keyboard selection as
// MusicTile. Set `size` (the photo's edge, the tile's width).
//   item: an author; size; selected; dpr; opened()
Item {
    id: root

    property var item: null
    property int size: MusicLook.gridCover.m
    property bool selected: false
    property real dpr: 1

    signal opened

    readonly property bool marked: selected && Music.keyNav

    width: size
    height: size + Look.space.sm + name.implicitHeight + Look.space.xs / 2 + line.implicitHeight
    Accessible.role: Accessible.Button
    Accessible.name: item?.name ?? ""
    Accessible.onPressAction: root.opened()

    MusicAuthorPhoto {
        id: photo
        width: root.size
        item: root.item
        dpr: root.dpr

        Rectangle {
            anchors.fill: parent
            radius: width / 2
            color: Theme.onSurface
            opacity: root.marked ? Look.stateLayer.press : mouse.containsMouse ? Look.stateLayer.hover : 0
        }
        SelectionRing {
            radius: width / 2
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
        horizontalAlignment: Text.AlignHCenter
        role: "bodyStrong"
        elide: Text.ElideRight
        text: root.item?.name ?? ""
    }
    Label {
        id: line
        anchors.top: name.bottom
        anchors.topMargin: Look.space.xs / 2
        width: root.width
        horizontalAlignment: Text.AlignHCenter
        role: "bodySmall"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: S.groupState(root.item)
    }
}
