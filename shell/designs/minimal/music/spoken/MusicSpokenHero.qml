import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The hero of the spoken pages (show, book, author, series), like the
// album page: the art (MusicLook.
// heroLarge, at the foot), then the kind line in capitals (a part of it
// can be a link: "AUDIOBOOK · SALTMARSH CHRONICLES · BOOK 2"), the title,
// the line under it (accent; a link when `subLink`), a quiet meta line,
// the description (two lines, "more" opens the rest), then the page's own
// children (progress, actions). Set the width.
//   art: a Component (the cover, photo or stack; heroLarge square)
//   kind, kindLink, kindTail; title; sub, subLink; meta; description
//   kindClicked(), subClicked()
Row {
    id: root

    property Component art: null
    property string kind: ""
    property string kindLink: ""
    property string kindTail: ""
    property string title: ""
    property string sub: ""
    property bool subLink: false
    property string meta: ""
    property string description: ""
    property bool moreText: false
    default property alias content: info.data

    signal kindClicked
    signal subClicked

    height: Math.max(MusicLook.heroLarge, info.implicitHeight)
    spacing: Look.space.xl

    Loader {
        anchors.bottom: parent.bottom
        width: MusicLook.heroLarge
        height: MusicLook.heroLarge
        sourceComponent: root.art
    }
    Column {
        id: info
        anchors.bottom: parent.bottom
        width: root.width - MusicLook.heroLarge - root.spacing
        spacing: Look.space.xs

        Row {
            width: parent.width
            Label {
                role: "label"
                color: Theme.onSurfaceVariant
                text: root.kind.toUpperCase() + (root.kindLink !== "" ? " · " : "")
            }
            Label {
                visible: root.kindLink !== ""
                width: Math.min(implicitWidth, parent.width - parent.children[0].width - tail.width)
                role: "label"
                color: Theme.primary
                elide: Text.ElideRight
                text: root.kindLink.toUpperCase()

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.kindClicked()
                }
            }
            Label {
                id: tail
                visible: text !== ""
                role: "label"
                color: Theme.onSurfaceVariant
                text: root.kindTail !== "" ? " · " + root.kindTail.toUpperCase() : ""
            }
        }
        Label {
            width: parent.width
            role: "headlineLarge"
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            text: root.title
        }
        Label {
            visible: text !== ""
            width: Math.min(implicitWidth, parent.width)
            role: "body"
            color: Theme.primary
            elide: Text.ElideRight
            text: root.sub

            MouseArea {
                anchors.fill: parent
                enabled: root.subLink
                cursorShape: Qt.PointingHandCursor
                onClicked: root.subClicked()
            }
        }
        Label {
            visible: text !== ""
            width: parent.width
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            elide: Text.ElideRight
            text: root.meta
        }
        Label {
            id: desc
            visible: text !== ""
            width: parent.width
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            wrapMode: Text.Wrap
            maximumLineCount: root.moreText ? 20 : 2
            elide: Text.ElideRight
            text: Music.hidden ? "" : root.description
        }
        Label {
            visible: desc.visible && (desc.truncated || root.moreText)
            role: "label"
            text: root.moreText ? "less" : "more"

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.moreText = !root.moreText
            }
        }
    }
}
