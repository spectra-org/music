import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."
import "../../../../../modules/music/spoken.js" as S

// An author's round photo (the server's image), else the
// initials on primaryContainer. Square: set the width.
//   item: an author; dpr
Item {
    id: root

    property var item: null
    property real dpr: 1

    readonly property bool hasPhoto: Music.coverOf(item) !== ""

    height: width

    Rectangle {
        anchors.fill: parent
        visible: !root.hasPhoto
        radius: width / 2
        color: Theme.primaryContainer

        Label {
            anchors.centerIn: parent
            role: "headlineLarge"
            font.pixelSize: Math.max(Look.type.title.size, Math.round(root.width * 0.27))
            color: Theme.onPrimaryContainer
            text: S.initials(root.item?.name)
        }
    }
    MusicCover {
        anchors.fill: parent
        visible: root.hasPhoto
        item: root.item
        dpr: root.dpr
        radius: width / 2
    }
}
