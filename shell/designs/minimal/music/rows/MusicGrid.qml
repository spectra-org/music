pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A grid of cover tiles (Home, Albums, an artist's albums): as many
// columns of at least MusicLook.gridCover[size] as fit, the covers share the
// width. Scrolls down; near the end it asks for more (`moreWanted`). Keys:
// arrows move, Enter opens. An optional header (an artist's hero) scrolls
// with it.
//   items: albums, artists, playlists or genres
//   size:  card size "s" | "m" | "l" (the smallest cover, MusicLook.gridCover)
//   fields: the tiles' lines (MusicTile)
//   dpr:   device pixel ratio
//   header: a Component above the grid
//   opened(item), played(item), moreWanted()
GridView {
    id: root

    property var items: []
    property string size: "m"
    property var fields: null
    property real dpr: 1
    // Text lines under a cover (books and episodes: 3, the time left).
    property int lines: 2

    signal opened(var item)
    signal played(var item)
    signal moreWanted

    readonly property int gap: Look.space.md
    readonly property int columns: Math.max(1, Math.floor((width + gap) / ((MusicLook.gridCover[size] ?? MusicLook.gridCover.m) + gap)))
    readonly property int cover: Math.floor((width - (columns - 1) * gap) / columns)

    clip: true
    boundsBehavior: Flickable.StopAtBounds
    activeFocusOnTab: true
    keyNavigationEnabled: true
    cellWidth: Math.floor(width / columns)
    cellHeight: cover + Look.space.sm + lines * Look.type.bodyStrong.size + Look.space.xl
    model: items
    Keys.onReturnPressed: opened(items[currentIndex])
    Keys.onEnterPressed: opened(items[currentIndex])
    // The selection shows while the keyboard is used.
    Keys.onPressed: event => {
        Music.keyNav = true;
        event.accepted = false;
    }
    onMovementStarted: Music.keyNav = false
    onAtYEndChanged: {
        if (atYEnd && items.length > 0)
            moreWanted();
    }

    WheelScroll {
        view: root
        onScrolled: Music.keyNav = false
    }

    delegate: MusicTile {
        required property var modelData
        required property int index
        item: modelData
        size: root.cover
        fields: root.fields
        dpr: root.dpr
        selected: root.activeFocus && root.currentIndex === index
        onOpened: root.opened(modelData)
        onPlayed: root.played(modelData)
    }
}
