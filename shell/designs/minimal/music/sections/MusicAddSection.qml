pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// "+ Add section" at the end of Home while editing (in place, and the edit
// sheet): the sources as chips; a click adds that section at the end (a
// playlist or genre opens its options to pick one). Set the width.
//   picked(kind)
Item {
    id: root

    signal picked(string kind)

    implicitHeight: col.implicitHeight + 2 * Look.space.md

    DashedFrame {
        anchors.fill: parent
        color: Theme.primary
        line: Look.stroke.hairline * 1.5
    }

    Column {
        id: col
        x: Look.space.md
        y: Look.space.md
        width: parent.width - 2 * Look.space.md
        spacing: Look.space.sm

        Row {
            spacing: Look.space.sm

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "add"
                size: Look.icon.md
                color: Theme.primary
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "bodyStrong"
                color: Theme.primary
                text: "Add section"
            }
        }
        Flow {
            width: parent.width
            spacing: Look.space.xs

            Repeater {
                model: MusicLayout.kinds.filter(k => !MusicLayout.spokenKinds.includes(k) || Music.serves(k === "continue_books" ? "audiobook" : "podcast"))

                Chip {
                    id: chip
                    required property string modelData
                    kind: "outline"
                    text: Music.shelfTitle(modelData)

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.picked(chip.modelData)
                    }
                }
            }
        }
    }
}
