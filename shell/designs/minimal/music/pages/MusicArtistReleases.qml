pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."
import "../../../../modules/music/music.js" as Words

// An artist's albums by release type: Albums, EPs, Singles,
// Compilations, Live, Appears on, each only when not empty, each a head
// (name and count) and the albums in the Albums page's look (grid with
// its card size and fields, or list). Set the width.
//   groups: [{key, text, items}] (music.js releaseGroups)
//   look: "grid" | "list"; size, fields: the grid's
//   opened(item), played(item)
Column {
    id: root

    property var groups: []
    property string look: "grid"
    property string size: "m"
    property var fields: null
    property real dpr: 1

    signal opened(var item)
    signal played(var item)

    spacing: Look.space.xl

    Repeater {
        model: root.groups

        Column {
            id: group
            required property var modelData
            width: root.width
            spacing: Look.space.sm

            Row {
                height: Look.control.sm
                spacing: Look.space.sm

                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    role: "title"
                    text: group.modelData.text
                }
                Chip {
                    anchors.verticalCenter: parent.verticalCenter
                    kind: "surface"
                    text: String(group.modelData.items.length)
                }
            }
            MusicSectionGrid {
                visible: root.look !== "list"
                width: parent.width
                items: group.modelData.items
                rows: group.modelData.items.length
                size: root.size
                covers: MusicLook.gridCover
                fields: Words.releaseFields(root.fields, group.modelData.key)
                dpr: root.dpr
                onOpened: item => root.opened(item)
                onPlayed: item => root.played(item)
            }
            Column {
                visible: root.look === "list"
                width: parent.width
                spacing: Look.space.xs / 2

                Repeater {
                    model: root.look === "list" ? group.modelData.items : []

                    MusicItemRow {
                        required property var modelData
                        width: group.width
                        item: modelData
                        showArtist: group.modelData.key === "appears_on"
                        dpr: root.dpr
                        onOpened: root.opened(modelData)
                    }
                }
            }
        }
    }
}
