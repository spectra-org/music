pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The edit sheet in place of the right panel while editing:
// "Layout" with Copy config and close, tabs Pages | Home | Now playing.
// Pages: each with up/down and a switch (shown). Home: each section with
// up/down, its look · size · rows, remove and its options opened inline;
// "+ Add section" and Reset. Now playing: the panel, lyrics and edit
// looks. The page beside it updates live. Set the height.
//   app: the MusicApp
Surface {
    id: root

    property var app: null
    property string tab: "home"
    property string open: ""

    readonly property var l: app?.layout ?? ({
            pages: [],
            home: []
        })

    function sub(s: var): string {
        const look = ({
                shelf: "Shelf",
                grid: "Grid",
                list: "List",
                "playlist-hero": "Playlist"
            })[s.look] ?? s.look;
        const n = ["shelf", "grid"].includes(s.look) ? s.rows + (s.rows === 1 ? " row" : " rows") : s.count + " items";
        return [look, s.size.toUpperCase(), n].concat(s.sourceName ? [s.sourceName] : []).join(" · ");
    }

    width: MusicLook.editSheet
    radius: Look.radiusInside(Look.radiusLarge)
    level: "high"
    bordered: false

    Item {
        id: head
        x: Look.padding
        y: Look.padding
        width: parent.width - 2 * Look.padding
        height: Look.control.md

        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "title"
            text: "Layout"
        }
        Row {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.sm

            Button {
                size: "sm"
                kind: "tonal"
                icon: "content_copy"
                text: "Copy config"
                onClicked: MusicLayout.copyConfig(root.app.place)
            }
            IconButton {
                kind: "plain"
                icon: "close"
                accessibleName: "Done"
                onClicked: root.app.editing = false
            }
        }
    }
    Segmented {
        id: tabs
        x: Look.padding
        anchors.top: head.bottom
        anchors.topMargin: Look.space.md
        width: parent.width - 2 * Look.padding
        equal: true
        interactive: true
        options: [
            {
                icon: "web",
                text: "Pages"
            },
            {
                icon: "home",
                text: "Home"
            },
            {
                icon: "lyrics",
                text: "Now playing"
            }
        ]
        current: ["pages", "home", "now"].indexOf(root.tab)
        onPicked: i => root.tab = ["pages", "home", "now"][i]
    }

    Flickable {
        id: sheetFlick
        anchors.top: tabs.bottom
        anchors.topMargin: Look.space.md
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Look.padding
        x: Look.padding
        width: parent.width - 2 * Look.padding
        clip: true
        contentWidth: width
        contentHeight: col.height
        boundsBehavior: Flickable.StopAtBounds

        WheelScroll {
            view: sheetFlick
        }

        Column {
            id: col
            width: parent.width
            spacing: Look.space.sm

            Label {
                width: parent.width
                role: "bodySmall"
                color: Theme.onSurfaceVariant
                wrapMode: Text.Wrap
                text: root.tab === "pages" ? "Order and show the pages of the navigation." : root.tab === "home" ? "Reorder, change or remove Home's sections." : "Where now playing and the lyrics show."
            }
            Repeater {
                model: root.tab === "pages" ? root.l.pages : []

                MusicEditSheetRow {
                    required property var modelData
                    required property int index
                    icon: MusicLayout.pageIcon(modelData.id)
                    text: MusicLayout.pageText(modelData.id)
                    first: index === 0
                    last: index === root.l.pages.length - 1
                    checkable: true
                    checked: modelData.shown
                    onMoved: dir => root.app.changeLayout(x => MusicLayout.movePage(x, index, index + dir))
                    onToggled: root.app.changeLayout(x => MusicLayout.togglePage(x, modelData.id))
                }
            }
            Repeater {
                model: root.tab === "home" ? root.l.home : []

                MusicEditSheetRow {
                    id: srow
                    required property var modelData
                    required property int index
                    icon: ({
                            shelf: "view_carousel",
                            grid: "grid_view",
                            list: "view_list",
                            "playlist-hero": "queue_music"
                        })[modelData.look] ?? "view_list"
                    text: modelData.title !== "" ? modelData.title : Music.shelfTitle(modelData.kind)
                    sub: root.sub(modelData)
                    first: index === 0
                    last: index === root.l.home.length - 1
                    removable: true
                    expandable: true
                    expanded: root.open === modelData.id
                    onMoved: dir => root.app.changeLayout(x => MusicLayout.moveSection(x, index, index + dir))
                    onRemoved: root.app.changeLayout(x => MusicLayout.removeSection(x, modelData.id))
                    onExpandToggled: root.open = root.open === modelData.id ? "" : modelData.id

                    MusicSectionOptions {
                        width: parent.width
                        app: root.app
                        section: srow.modelData
                    }
                }
            }
            MusicAddSection {
                visible: root.tab === "home"
                width: parent.width
                onPicked: kind => root.open = root.app.addSection(kind)
            }
            Column {
                visible: root.tab === "now"
                width: parent.width
                spacing: Look.space.md

                MusicLayoutChoice {
                    width: parent.width
                    app: root.app
                    layoutKey: "nowPlaying"
                }
                MusicLayoutChoice {
                    width: parent.width
                    app: root.app
                    layoutKey: "tab"
                }
                MusicLayoutChoice {
                    width: parent.width
                    app: root.app
                    layoutKey: "lyrics"
                }
            }
            Button {
                kind: "tonal"
                icon: "restart_alt"
                text: "Reset"
                onClicked: MusicLayout.reset(root.app.place)
            }
        }
    }
}
