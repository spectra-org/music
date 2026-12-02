import QtQuick
import "../../../../core"
import "../../blocks"
import "../.."

// A sidebar section's header, one style for Podcasts, Audiobooks and Your
// playlists: a hairline, then the uppercase label, the section's own
// controls (`trailing`) and the fold chevron. With `library` set the label
// is the library's name with a small chevron ("HÖRBÜCHER ⌄"), a button
// that opens the section's library menu. Set the width.
//   text: the label (shown uppercase); folded; trailing: items after the
//   label (a switch, sort, …); folding: false hides the chevron
//   library: the picked library's name ("" = no library button)
//   toggled(): the chevron was clicked
//   libraryClicked(anchor): the library button was activated
Column {
    id: root

    property string text: ""
    property bool folded: false
    property bool folding: true
    property string library: ""
    default property alias trailing: extra.data

    signal toggled
    signal libraryClicked(Item anchor)

    spacing: Look.space.sm
    topPadding: Look.space.sm

    Rectangle {
        x: Look.space.sm
        width: root.width - 2 * Look.space.sm
        height: Look.stroke.hairline
        color: Theme.outlineVariant
    }
    Item {
        width: root.width
        height: Look.control.sm

        Item {
            id: head
            readonly property real room: extra.x - x - Look.space.xs / 2
            x: Look.space.md
            width: room
            height: parent.height

            Label {
                id: label
                visible: root.library === ""
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, head.room)
                role: "label"
                color: Theme.onSurfaceVariant
                elide: Text.ElideRight
                text: root.text.toUpperCase()
            }
            ButtonBase {
                id: lib
                visible: root.library !== ""
                // The text stays where the plain label is; the hover
                // layer reaches a little past it.
                x: -Look.space.sm / 2
                anchors.verticalCenter: parent.verticalCenter
                width: libRow.implicitWidth + Look.space.sm
                height: Look.control.sm - Look.space.sm
                fill: "transparent"
                contentColor: Theme.onSurfaceVariant
                Accessible.name: root.text + " library: " + root.library
                onClicked: root.libraryClicked(lib)

                Row {
                    id: libRow
                    x: Look.space.sm / 2
                    anchors.verticalCenter: parent.verticalCenter

                    Label {
                        id: libText
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, Math.max(0, head.room - more.width))
                        role: "label"
                        color: Theme.onSurfaceVariant
                        elide: Text.ElideRight
                        text: root.library.toUpperCase()
                    }
                    Icon {
                        id: more
                        anchors.verticalCenter: parent.verticalCenter
                        name: "expand_more"
                        size: Look.icon.sm
                        color: Theme.onSurfaceVariant
                    }
                }
            }
        }
        Row {
            id: extra
            anchors.right: chevron.visible ? chevron.left : parent.right
            anchors.rightMargin: chevron.visible ? 0 : Look.space.xs
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.xs / 2
        }
        IconButton {
            id: chevron
            visible: root.folding
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: "plain"
            icon: root.folded ? "expand_more" : "expand_less"
            accessibleName: root.folded ? "Show " + root.text : "Fold " + root.text
            onClicked: root.toggled()
        }
    }
}
