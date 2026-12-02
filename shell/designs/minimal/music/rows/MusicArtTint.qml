import QtQuick
import "../../../../core"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/spoken.js" as S

// Placeholder art for a book, series or show (never the music vinyl):
// the kind's glyph (a book, a series, a show) in a
// palette role picked by a stable hash of the item (S.artKey), on that
// role at MusicLook.artTint over surfaceContainerHigh; at hero size the
// kind's word under the glyph. Set width and height.
//   item; radius
Item {
    id: root

    property var item: null
    property real radius: Look.radiusSmall

    readonly property color role: Theme.accents[S.hashIndex(S.artKey(item), Theme.accents.length)] ?? Theme.primary
    readonly property bool hero: width >= MusicLook.heroLarge - Look.space.xl

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: Look.surfaceColor("high")
    }
    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.role
        opacity: MusicLook.artTint
    }
    Column {
        anchors.centerIn: parent
        spacing: Look.space.xs

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: S.artGlyph(root.item)
            // About a third of the tile (72 at 220, 52 at 147, 24 at 48).
            size: Math.max(Look.icon.sm, Math.round(root.width * 0.34))
            filled: true
            color: root.role
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: root.hero
            role: "label"
            color: Theme.onSurfaceVariant
            text: S.artWord(root.item).toUpperCase()
        }
    }
}
