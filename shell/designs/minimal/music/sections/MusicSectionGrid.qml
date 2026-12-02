pragma ComponentBehavior: Bound

import QtQuick
import "../../blocks"
import "../.."
import ".."

// A grid section (Home): as many columns of at least the card size's
// cover as fit, `rows` rows of them, no scrolling of its own (Home
// scrolls). Set the width.
//   items, size ("s"|"m"|"l"), rows (1-3), dpr, covers (sizes), fields
//   opened(item), played(item)
Grid {
    id: root

    property var items: []
    property string size: "m"
    property int rows: 1
    property real dpr: 1
    // The smallest cover per size (an artist's release sections: the grid's).
    property var covers: MusicLook.sectionGrid
    property var fields: null

    signal opened(var item)
    signal played(var item)
    signal menuRequested(var item, Item anchor)

    readonly property int gap: Look.space.md
    readonly property int cols: Math.max(1, Math.floor((width + gap) / ((covers[size] ?? covers.m) + gap)))
    readonly property int cover: Math.floor((width - (cols - 1) * gap) / cols)

    columns: cols
    columnSpacing: gap
    rowSpacing: Look.space.md

    Repeater {
        model: root.items.slice(0, root.cols * root.rows)

        MusicTile {
            required property var modelData
            item: modelData
            size: root.cover
            fields: root.fields
            dpr: root.dpr
            onOpened: root.opened(modelData)
            onPlayed: root.played(modelData)
            onMenuRequested: anchor => root.menuRequested(modelData, anchor)
        }
    }
}
