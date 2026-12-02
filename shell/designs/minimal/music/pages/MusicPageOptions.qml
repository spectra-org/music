pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A page's head: the sort chips (pages with sorts) and a "view"
// button that opens the page's options under them: grid | list, card size
// S/M/L (grid), the fields the items show. Saved with the layout. Set the
// width.
//   app: the MusicApp; page: the page id (albums, artists, songs,
//   playlists, genres); sorts: show the sort chips
//   sortPicked(key): after the sort was saved
Column {
    id: root

    property var app: null
    property string page: "albums"
    property bool sorts: false
    property bool open: false
    // The options shown (default: the page's from the layout).
    property var opts: app ? MusicLayout.pageOptsOf(app.layout, page) : ({})

    signal sortPicked(string key)
    readonly property var fields: MusicLayout.pageFields[page] ?? []

    function set(key: string, value: var): void {
        app.changeLayout(l => MusicLayout.setPageOpt(l, root.page, key, value));
    }

    spacing: Look.space.sm

    component PickChip: Chip {
        id: pc
        property bool on: false
        signal clicked
        kind: on ? "accent" : "surface"
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: pc.clicked()
        }
    }

    Item {
        width: parent.width
        height: Math.max(sortRow.height, Look.control.md)

        Flow {
            id: sortRow
            visible: root.sorts
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - viewButton.width - Look.space.sm
            spacing: Look.space.xs

            Repeater {
                model: root.sorts ? Music.sorts : []

                PickChip {
                    required property var modelData
                    on: (root.opts.sort ?? "newest") === modelData.key
                    icon: modelData.key === "starred" ? "star" : ""
                    text: modelData.text
                    onClicked: {
                        root.set("sort", modelData.key);
                        root.sortPicked(modelData.key);
                    }
                }
            }
        }
        IconButton {
            id: viewButton
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: root.open ? "filled" : "tonal"
            icon: "tune"
            accessibleName: "View options"
            onClicked: root.open = !root.open
        }
    }

    Flow {
        visible: root.open
        width: parent.width
        spacing: Look.space.md

        Segmented {
            interactive: true
            options: [
                {
                    icon: "grid_view",
                    text: "Grid"
                },
                {
                    icon: "view_list",
                    text: "List"
                }
            ]
            current: root.opts.look === "list" ? 1 : 0
            onPicked: i => root.set("look", i === 1 ? "list" : "grid")
        }
        Segmented {
            visible: root.opts.look !== "list"
            interactive: true
            options: [
                {
                    icon: "",
                    text: "S"
                },
                {
                    icon: "",
                    text: "M"
                },
                {
                    icon: "",
                    text: "L"
                }
            ]
            current: ["s", "m", "l"].indexOf(root.opts.size ?? "m")
            onPicked: i => root.set("size", ["s", "m", "l"][i])
        }
        Row {
            spacing: Look.space.xs

            Repeater {
                model: root.fields

                PickChip {
                    required property string modelData
                    readonly property var shown: root.opts.fields ?? []
                    on: shown.includes(modelData)
                    icon: on ? "check" : ""
                    text: MusicLayout.fieldText[modelData] ?? modelData
                    onClicked: root.set("fields", on ? shown.filter(f => f !== modelData) : shown.concat([modelData]))
                }
            }
        }
    }
}
