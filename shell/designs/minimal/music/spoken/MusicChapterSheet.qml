import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The playing book's chapters where music has its queue (the compact
// queue sheet, the Queue page): a "Chapters" head with the count (and
// close), the list; none (an episode): an empty state. Set width and
// height.
//   closable: the close button (the Queue page has none)
//   closeRequested()
Item {
    id: root

    property bool closable: true

    signal closeRequested

    readonly property int count: Music.spoken.chapters.length

    Item {
        id: head
        width: parent.width
        height: Look.control.md

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.sm

            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "headline"
                text: "Chapters"
            }
            Label {
                visible: root.count > 0
                anchors.verticalCenter: parent.verticalCenter
                role: "caption"
                color: Theme.onSurfaceVariant
                text: root.count + (root.count === 1 ? " chapter" : " chapters")
            }
        }
        IconButton {
            visible: root.closable
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            size: "sm"
            kind: "tonal"
            icon: "close"
            accessibleName: "Close the chapters"
            onClicked: root.closeRequested()
        }
    }

    MusicChapterList {
        visible: root.count > 0
        anchors.top: head.bottom
        anchors.topMargin: Look.space.sm
        anchors.bottom: parent.bottom
        width: parent.width
    }
    Column {
        visible: root.count === 0
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * Look.padding, Look.fieldWidth)
        spacing: Look.space.sm

        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: "format_list_numbered"
            size: Look.icon.xl
            color: Theme.onSurfaceVariant
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "title"
            text: "No chapters"
        }
        Label {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            role: "body"
            color: Theme.onSurfaceVariant
            text: Music.spoken.book ? "This book has none." : "This episode has none."
        }
    }
}
