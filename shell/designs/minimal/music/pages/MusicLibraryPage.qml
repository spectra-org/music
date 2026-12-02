import QtQuick
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Library (the bottom bar's slot): Albums, Artists, Songs and Genres as tabs
// over the chosen one's page.
//   app: the MusicApp
Item {
    id: root

    property var app: null
    property real dpr: 1
    property string shown: "albums"

    readonly property var kinds: ["albums", "artists", "songs", "genres"]

    function focusFirst(): void {
        loader.item?.focusFirst?.();
    }

    Segmented {
        id: tabs
        width: parent.width
        equal: true
        interactive: true
        options: root.kinds.map(k => ({
                    icon: MusicLayout.pageIcon(k),
                    text: MusicLayout.pageText(k)
                }))
        current: root.kinds.indexOf(root.shown)
        onPicked: i => root.shown = root.kinds[i]
    }
    Loader {
        id: loader
        anchors.top: tabs.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        width: parent.width
        sourceComponent: root.shown === "albums" ? albums : root.shown === "songs" ? songs : collection
    }
    Component {
        id: albums
        MusicAlbumsPage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: songs
        MusicSongsPage {
            app: root.app
            dpr: root.dpr
        }
    }
    Component {
        id: collection
        MusicCollectionPage {
            app: root.app
            kind: root.shown
            dpr: root.dpr
        }
    }
}
