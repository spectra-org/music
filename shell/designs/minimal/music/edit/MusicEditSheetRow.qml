import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// A row in the edit sheet: move up/down, a glyph, the name and
// a line under it, a switch (pages: shown) or remove (sections), and a
// chevron that opens the item's options under it (sections).
//   icon, text, sub; first, last: no up / no down
//   checkable, checked: the switch; removable: the remove button
//   expandable, expanded: the chevron
//   moved(dir), toggled(), removed(), expandToggled()
Surface {
    id: root

    property string icon: ""
    property string text: ""
    property string sub: ""
    property bool first: false
    property bool last: false
    property bool checkable: false
    property bool checked: false
    property bool removable: false
    property bool expandable: false
    property bool expanded: false
    default property alias extra: more.data

    signal moved(int dir)
    signal toggled
    signal removed
    signal expandToggled

    width: parent?.width ?? 0
    height: line.height + (expanded ? more.childrenRect.height + Look.space.md : 0)
    radius: Look.radiusNormal
    level: "high"
    bordered: false

    Item {
        id: line
        width: parent.width
        height: Look.control.lg + Look.space.sm

        Column {
            id: arrows
            x: Look.space.xs
            anchors.verticalCenter: parent.verticalCenter

            IconButton {
                width: Look.control.sm
                height: Look.control.sm / 1.5
                kind: "plain"
                icon: "keyboard_arrow_up"
                enabled: !root.first
                accessibleName: "Move up"
                onClicked: root.moved(-1)
            }
            IconButton {
                width: Look.control.sm
                height: Look.control.sm / 1.5
                kind: "plain"
                icon: "keyboard_arrow_down"
                enabled: !root.last
                accessibleName: "Move down"
                onClicked: root.moved(1)
            }
        }
        Icon {
            id: glyph
            anchors.left: arrows.right
            anchors.leftMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            name: root.icon
            size: Look.icon.md
            color: Theme.onSurface
        }
        Column {
            anchors.left: glyph.right
            anchors.leftMargin: Look.space.md
            anchors.right: tail.left
            anchors.rightMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter

            Label {
                width: parent.width
                role: "bodyStrong"
                elide: Text.ElideRight
                text: root.text
            }
            Label {
                visible: text !== ""
                width: parent.width
                role: "bodySmall"
                color: Theme.onSurfaceVariant
                elide: Text.ElideRight
                text: root.sub
            }
        }
        Row {
            id: tail
            anchors.right: parent.right
            anchors.rightMargin: Look.space.sm
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.xs

            Switch {
                visible: root.checkable
                anchors.verticalCenter: parent.verticalCenter
                checked: root.checked
                accessibleName: root.text
                onToggled: root.toggled()
            }
            IconButton {
                visible: root.removable
                anchors.verticalCenter: parent.verticalCenter
                size: "sm"
                kind: "plain"
                icon: "close"
                accessibleName: "Remove"
                onClicked: root.removed()
            }
            IconButton {
                visible: root.expandable
                anchors.verticalCenter: parent.verticalCenter
                size: "sm"
                kind: "plain"
                icon: root.expanded ? "expand_more" : "chevron_right"
                accessibleName: "Options"
                onClicked: root.expandToggled()
            }
        }
    }
    Item {
        id: more
        visible: root.expanded
        x: Look.space.md
        y: line.height
        width: parent.width - 2 * Look.space.md
    }
}
