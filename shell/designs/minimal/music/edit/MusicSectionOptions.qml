pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A Home section's options (the ⚙ popover, the edit sheet's open row):
// source (a drop-down: the kinds, then which playlist or genre), look, size, rows or how many
// items, the "All" button, the title. Every change applies at once. Set
// the width.
//   app: the MusicApp; section: the section
Column {
    id: root

    property var app: null
    property var section: null

    readonly property string kind: section?.kind ?? "recent"
    readonly property bool tracks: MusicLayout.trackKinds.includes(kind)
    readonly property bool rowsLook: ["shelf", "grid"].includes(section?.look)
    // Playlists or genres to pick from (kept lists; asked for when shown).
    property var sources: []
    // The source's choices are open (they start open while a playlist or
    // genre section has none picked).
    property bool picking: false

    function patch(p: var): void {
        app.changeLayout(l => MusicLayout.patchSection(l, section.id, p));
    }
    function loadSources(): void {
        if (kind !== "playlist" && kind !== "genre") {
            sources = [];
            return;
        }
        const k = kind === "playlist" ? "playlists" : "genres";
        sources = Music.cached(k, {})?.items ?? [];
        Music.list(k, {}, r => {
            if (root && r.ok && root.kind + "s" === k)
                root.sources = r.items ?? [];
        });
    }
    onKindChanged: loadSources()
    Component.onCompleted: loadSources()

    spacing: Look.space.md

    component Caption: Label {
        role: "label"
        color: Theme.onSurfaceVariant
    }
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

    Caption {
        text: "Source"
    }
    // The source as a drop-down: its glyph, name (and the
    // playlist's or genre's), a click shows the choices under it.
    Rectangle {
        width: parent.width
        height: Look.control.md
        radius: Look.radiusSmall
        color: Theme.surfaceContainerHighest

        Icon {
            id: srcIcon
            x: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            name: ({
                    playlist: "queue_music",
                    genre: "category",
                    top_artists: "person",
                    recent_songs: "music_note",
                    top_songs: "music_note"
                })[root.kind] ?? "album"
            size: Look.icon.sm
            color: Theme.onSurface
        }
        Label {
            anchors.left: srcIcon.right
            anchors.leftMargin: Look.space.sm
            anchors.right: srcMore.left
            anchors.rightMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            role: "body"
            elide: Text.ElideRight
            text: Music.shelfTitle(root.kind).replace("From your playlists", "Playlist") + ((root.section?.sourceName ?? "") !== "" ? " · " + root.section.sourceName : "")
        }
        Icon {
            id: srcMore
            anchors.right: parent.right
            anchors.rightMargin: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            name: root.picking ? "expand_less" : "expand_more"
            size: Look.icon.md
            color: Theme.onSurfaceVariant
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: root.picking = !root.picking
        }
    }
    Flow {
        visible: root.picking
        width: parent.width
        spacing: Look.space.xs

        Repeater {
            model: MusicLayout.kinds.filter(k => !MusicLayout.spokenKinds.includes(k) || Music.serves(k === "continue_books" ? "audiobook" : "podcast"))

            PickChip {
                required property string modelData
                on: root.kind === modelData
                text: Music.shelfTitle(modelData)
                onClicked: root.patch({
                    kind: modelData,
                    source: "",
                    sourceName: "",
                    look: MusicLayout.trackKinds.includes(modelData) ? (modelData === "playlist" ? "playlist-hero" : "list") : "shelf"
                })
            }
        }
    }
    Flow {
        visible: (root.kind === "playlist" || root.kind === "genre") && (root.picking || (root.section?.source ?? "") === "")
        width: parent.width
        spacing: Look.space.xs

        Repeater {
            model: root.sources

            PickChip {
                required property var modelData
                on: Music.sameId(root.section?.source ?? "", modelData.id)
                icon: root.kind === "playlist" ? "queue_music" : "category"
                text: modelData.name ?? ""
                onClicked: root.patch({
                    source: modelData.id,
                    sourceName: modelData.name ?? ""
                })
            }
        }
    }

    MusicChoiceRow {
        width: parent.width
        text: "Look"
        options: [["shelf", "Shelf"], ["grid", "Grid"], ["list", "List"]].concat(root.kind === "playlist" ? [["playlist-hero", "Playlist"]] : [])
        value: root.section?.look ?? "shelf"
        onPicked: key => root.patch({
                look: key
            })
    }
    MusicChoiceRow {
        visible: root.section?.look !== "list"
        width: parent.width
        text: "Size"
        options: [["s", "S"], ["m", "M"], ["l", "L"]]
        value: root.section?.size ?? "m"
        onPicked: key => root.patch({
                size: key
            })
    }
    MusicChoiceRow {
        width: parent.width
        text: root.rowsLook ? "Rows" : root.tracks ? "Songs shown" : "Items shown"
        options: (root.rowsLook ? [1, 2, 3] : [3, 5, 10]).map(n => [n, String(n)])
        value: root.rowsLook ? (root.section?.rows ?? 1) : (root.section?.count ?? 5)
        onPicked: key => root.patch(root.rowsLook ? {
                rows: key
            } : {
                count: key
            })
    }
    Item {
        width: parent.width
        height: Look.control.sm

        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "body"
            text: "\"All\" button"
        }
        Switch {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            checked: root.section?.all !== false
            accessibleName: "All button"
            onToggled: root.patch({
                all: !checked
            })
        }
    }
    Caption {
        text: "Title"
    }
    Field {
        width: parent.width
        icon: "edit"
        fill: Theme.surfaceContainerHighest
        placeholder: Music.shelfTitle(root.kind)
        text: root.section?.title ?? ""
        onAccepted: root.patch({
            title: text.trim()
        })
    }
}
