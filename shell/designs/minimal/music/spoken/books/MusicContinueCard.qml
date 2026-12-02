import QtQuick
import Quickshell.Widgets
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/spoken.js" as S

// A book on the Library's Continue strip: the cover, title,
// author, the time left in the accent, a play button that resumes, a thin
// bar of how far along the card's foot. A click opens the book; a
// right-click asks for its menu.
//   item: a book in progress; dpr; opened(), played(), menuRequested(anchor)
Item {
    id: root

    property var item: null
    property real dpr: 1

    signal opened
    signal played
    signal menuRequested(Item anchor)

    implicitHeight: MusicLook.mini + 2 * Look.space.sm

    ClippingRectangle {
        anchors.fill: parent
        radius: Look.radiusNormal
        color: Theme.surface
        border.width: Look.style === "outlined" ? Look.stroke.hairline : 0
        border.color: Theme.outlineVariant

        Rectangle {
            anchors.fill: parent
            color: Theme.onSurface
            opacity: mouse.containsMouse ? Look.stateLayer.hover : 0
        }
        Rectangle {
            anchors.bottom: parent.bottom
            height: Look.stroke.ring + 1
            width: parent.width * S.fraction(root.item?.progress ?? null)
            color: Theme.primary
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: e => e.button === Qt.RightButton ? root.menuRequested(play) : root.opened()
    }
    MusicCover {
        id: cover
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        width: MusicLook.mini - Look.space.sm
        height: width
        item: root.item
        dpr: root.dpr
        radius: Look.radiusSmall
    }
    Column {
        anchors.left: cover.right
        anchors.leftMargin: Look.space.md
        anchors.right: play.left
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs / 2

        Label {
            width: parent.width
            role: "bodyStrong"
            elide: Text.ElideRight
            text: root.item?.title ?? ""
        }
        Label {
            width: parent.width
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: S.bookSub(root.item)
        }
        Label {
            width: parent.width
            role: "label"
            color: Theme.primary
            elide: Text.ElideRight
            text: S.progressText(root.item)
        }
    }
    IconButton {
        id: play
        anchors.right: parent.right
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        size: "sm"
        kind: "filled"
        icon: "play_arrow"
        accessibleName: "Continue"
        onClicked: root.played()
    }
}
