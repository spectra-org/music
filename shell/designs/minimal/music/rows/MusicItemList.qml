pragma ComponentBehavior: Bound

import QtQuick
import "../../blocks"
import "../.."
import ".."

// A list of albums, artists, playlists or genres as rows (a page's
// list look): a click or Enter opens one; near the end it asks for more.
//   items, dpr
//   opened(item), moreWanted()
ListView {
    id: root

    property var items: []
    property real dpr: 1

    signal opened(var item)
    signal moreWanted

    function forceFirst(): void {
        itemAtIndex(0)?.forceActiveFocus();
    }

    clip: true
    spacing: Look.space.xs / 2
    boundsBehavior: Flickable.StopAtBounds
    keyNavigationEnabled: false
    model: items
    onAtYEndChanged: {
        if (atYEnd && items.length > 0)
            moreWanted();
    }

    WheelScroll {
        view: root
    }

    delegate: MusicItemRow {
        required property var modelData
        required property int index
        width: ListView.view.width
        item: modelData
        dpr: root.dpr
        onOpened: root.opened(modelData)
        onActiveFocusChanged: if (activeFocus)
            root.positionViewAtIndex(index, ListView.Contain)
    }
}
