pragma ComponentBehavior: Bound

import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A shelf (Home): covers in `rows` rows scrolling sideways, card
// size S/M/L. Keys: arrows move, Enter opens. Set the width.
//   items, size ("s"|"m"|"l"), rows (1-3), dpr
//   opened(item), played(item)
GridView {
    id: root

    property var items: []
    property string size: "m"
    property int rows: 1
    property real dpr: 1

    signal opened(var item)
    signal played(var item)
    signal menuRequested(var item, Item anchor)

    readonly property int cover: MusicLook.shelfCover[size] ?? MusicLook.shelfCover.m
    readonly property int tileHeight: cover + 2 * Look.space.sm + 2 * Look.type.bodyStrong.size

    // The last row's gap stays empty (MusicSection counts it out).
    height: rows * cellHeight
    flow: GridView.FlowTopToBottom
    cellWidth: cover + Look.space.md
    cellHeight: tileHeight + Look.space.md
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    activeFocusOnTab: true
    keyNavigationEnabled: true
    model: items
    Keys.onReturnPressed: opened(items[currentIndex])
    Keys.onEnterPressed: opened(items[currentIndex])
    Keys.onPressed: event => {
        Music.keyNav = true;
        event.accepted = false;
    }
    onMovementStarted: Music.keyNav = false

    WheelScroll {
        view: root
        sideways: true
        onScrolled: Music.keyNav = false
    }

    delegate: MusicTile {
        required property var modelData
        required property int index
        item: modelData
        size: root.cover
        dpr: root.dpr
        selected: root.activeFocus && root.currentIndex === index
        onOpened: root.opened(modelData)
        onPlayed: root.played(modelData)
        onMenuRequested: anchor => root.menuRequested(modelData, anchor)
    }
}
