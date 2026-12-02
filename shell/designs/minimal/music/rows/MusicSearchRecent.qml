pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// Recent searches, shown by the Search page while its field is
// empty: a head ("Recent searches", Clear all), then one row per search
// (newest first): a click or Enter runs it again, × or Delete removes it.
// Rows take the keyboard (Tab, Up/Down). Nothing while the history is
// empty, off or hidden (sharing). Set the width.
//   picked(query)
Column {
    id: root

    signal picked(string query)

    readonly property var items: Music.hidden ? [] : MusicSearchHistory.items

    function focusFirst(): bool {
        const r = rows.itemAt(0);
        if (!r)
            return false;
        r.forceActiveFocus();
        return true;
    }

    visible: items.length > 0
    spacing: Look.space.xs / 2

    Item {
        width: parent.width
        height: Look.control.md

        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "title"
            text: "Recent searches"
        }
        Button {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: "tonal"
            text: "Clear all"
            onClicked: MusicSearchHistory.clear()
        }
    }

    Repeater {
        id: rows
        model: root.items

        ListRow {
            id: row
            required property string modelData
            required property int index
            width: root.width
            height: Look.control.md + Look.space.xs
            selected: activeFocus && Music.keyNav
            activeFocusOnTab: true
            Accessible.name: "Search again: " + modelData
            onClicked: root.picked(modelData)
            Keys.onReturnPressed: root.picked(modelData)
            Keys.onEnterPressed: root.picked(modelData)
            Keys.onDeletePressed: MusicSearchHistory.remove(modelData)
            Keys.onUpPressed: (rows.itemAt(index - 1) ?? row).forceActiveFocus()
            Keys.onDownPressed: (rows.itemAt(index + 1) ?? row).forceActiveFocus()
            Keys.onPressed: event => {
                Music.keyNav = true;
                event.accepted = false;
            }

            Icon {
                id: glyph
                x: Look.space.md
                anchors.verticalCenter: parent.verticalCenter
                name: "history"
                size: Look.icon.md
                color: row.fgVariant
            }
            Label {
                anchors.left: glyph.right
                anchors.leftMargin: Look.space.md
                anchors.right: drop.left
                anchors.rightMargin: Look.space.sm
                anchors.verticalCenter: parent.verticalCenter
                role: "body"
                color: row.fg
                elide: Text.ElideRight
                text: row.modelData
            }
            IconButton {
                id: drop
                anchors.right: parent.right
                anchors.rightMargin: Look.space.xs
                anchors.verticalCenter: parent.verticalCenter
                size: "sm"
                kind: "plain"
                icon: "close"
                accessibleName: "Remove " + row.modelData + " from recent searches"
                activeFocusOnTab: false
                onClicked: MusicSearchHistory.remove(row.modelData)
            }
        }
    }
}
