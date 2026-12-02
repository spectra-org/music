pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../../../modules/music"
import "../../../blocks"
import "../../.."
import "../.."

// Authors (round photos) or series and collections (stacked
// covers) as a grid like MusicGrid: as many columns of at least
// MusicLook.gridCover.m as fit, arrows move, Enter opens; WheelScroll. An
// optional header scrolls with it.
//   items; index: a MusicBookIndex (the stacks' covers); dpr; opened(item)
GridView {
    id: root

    property var items: []
    property var index: null
    property real dpr: 1

    signal opened(var item)

    readonly property int gap: Look.space.md
    readonly property bool authors: (items[0]?.kind ?? "") === "author"
    readonly property int columns: Math.max(1, Math.floor((width + gap) / (MusicLook.gridCover.m + gap)))
    readonly property int cover: Math.floor((width - (columns - 1) * gap) / columns)

    clip: true
    boundsBehavior: Flickable.StopAtBounds
    activeFocusOnTab: true
    keyNavigationEnabled: true
    cellWidth: Math.floor(width / columns)
    cellHeight: cover + Look.space.sm + (authors ? 2 : 3) * Look.type.bodyStrong.size + (authors ? 0 : Look.space.sm + Look.mediaTrack) + Look.space.xl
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
        onScrolled: Music.keyNav = false
    }

    delegate: Loader {
        id: cell
        required property var modelData
        required property int index
        sourceComponent: cell.modelData.kind === "author" ? authorTile : stackTile

        Component {
            id: authorTile
            MusicAuthorTile {
                item: cell.modelData
                size: root.cover
                dpr: root.dpr
                selected: root.activeFocus && root.currentIndex === cell.index
                onOpened: root.opened(cell.modelData)
            }
        }
        Component {
            id: stackTile
            MusicStackTile {
                item: cell.modelData
                covers: root.index ? root.index.covers(cell.modelData) : [cell.modelData]
                size: root.cover
                dpr: root.dpr
                selected: root.activeFocus && root.currentIndex === cell.index
                onOpened: root.opened(cell.modelData)
            }
        }
    }
}
