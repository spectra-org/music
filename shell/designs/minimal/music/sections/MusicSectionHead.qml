pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A Home section's head line: its title, a tag chip (a playlist's or
// genre's name, else what it is counted over: "all time"), and "All" (Random too: its picks change with each sync). Editing
// (in place): a drag handle first, then look, size and rows/count chips (a
// click steps through them), the options button and remove.
//   section: the section; editing: the edit controls
//   handleArea: (read) the handle's MouseArea
//   allClicked(), lookStepped(), sizeStepped(), countStepped(),
//   optionsClicked(anchor), removeClicked()
Item {
    id: root

    property var section: null
    property bool editing: false
    property bool optionsOpen: false
    readonly property alias handleArea: grip

    signal allClicked
    signal lookStepped
    signal sizeStepped
    signal countStepped
    signal optionsClicked(Item anchor)
    signal removeClicked

    readonly property bool tracks: MusicLayout.trackKinds.includes(section?.kind ?? "")
    readonly property string title: (section?.title ?? "") !== "" ? section.title : Music.shelfTitle(section?.kind ?? "")
    readonly property string lookText: ({
            shelf: "Shelf",
            grid: "Grid",
            list: "List",
            "playlist-hero": "Playlist"
        })[section?.look] ?? ""
    readonly property string lookIcon: ({
            shelf: "view_carousel",
            grid: "grid_view",
            list: "view_list",
            "playlist-hero": "queue_music"
        })[section?.look] ?? "view_list"

    height: Look.control.sm

    component StepChip: Chip {
        id: sc
        signal clicked
        kind: "surface"
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: sc.clicked()
        }
    }

    Row {
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Icon {
            visible: root.editing
            anchors.verticalCenter: parent.verticalCenter
            name: "drag_indicator"
            size: Look.icon.md
            color: Theme.outline

            MouseArea {
                id: grip
                anchors.fill: parent
                anchors.margins: -Look.space.xs
                enabled: root.editing
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                preventStealing: true
            }
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "title"
            text: root.title
        }
        Chip {
            visible: !root.editing && text !== ""
            anchors.verticalCenter: parent.verticalCenter
            kind: "surface"
            text: (root.section?.sourceName ?? "") !== "" && root.section.sourceName !== root.title ? root.section.sourceName : Music.shelfTag(root.section?.kind ?? "")
        }
        StepChip {
            visible: root.editing
            anchors.verticalCenter: parent.verticalCenter
            icon: root.lookIcon
            text: root.lookText + " ▾"
            onClicked: root.lookStepped()
        }
        StepChip {
            visible: root.editing
            anchors.verticalCenter: parent.verticalCenter
            text: (root.section?.size ?? "m").toUpperCase()
            onClicked: root.sizeStepped()
        }
        StepChip {
            visible: root.editing
            anchors.verticalCenter: parent.verticalCenter
            text: ["shelf", "grid"].includes(root.section?.look) ? (root.section?.rows ?? 1) + ((root.section?.rows ?? 1) === 1 ? " row" : " rows") : (root.section?.count ?? 6) + (root.tracks ? " songs" : " items")
            onClicked: root.countStepped()
        }
        IconButton {
            id: gear
            visible: root.editing
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: root.optionsOpen ? "filled" : "tonal"
            icon: "settings"
            accessibleName: "Section options"
            onClicked: root.optionsClicked(gear)
        }
        IconButton {
            visible: root.editing
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: "plain"
            icon: "close"
            accessibleName: "Remove this section"
            onClicked: root.removeClicked()
        }
    }

    // "All" as the same Chip as the filter and sort chips (one scale).
    Chip {
        id: allChip
        visible: !root.editing && (root.section?.all ?? true)
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        kind: "surface"
        text: "All"
        Accessible.role: Accessible.Button
        Accessible.name: "All"

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: root.allClicked()
        }
    }
}
