pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../../../modules/music/keys.js" as Keymap
import "../../blocks"
import "../.."
import ".."

// While a chord waits for its second key (G then H, A, …): a small
// pill at the bottom centre with the first key and what may follow.
//   pending: the chord's first key ("" = hidden)
Surface {
    id: root

    property string pending: ""
    readonly property var next: pending === "" ? [] : Keymap.continuations(pending)

    visible: opacity > 0
    opacity: pending !== "" ? 1 : 0
    width: line.implicitWidth + 2 * Look.space.lg
    height: Look.control.md
    radius: Look.radiusFull
    level: "highest"
    floating: true
    Behavior on opacity {
        SmallAnim {}
    }

    Row {
        id: line
        anchors.centerIn: parent
        spacing: Look.space.md

        MusicKeyCap {
            anchors.verticalCenter: parent.verticalCenter
            steps: root.pending === "" ? [] : Keymap.caps(root.pending)
        }
        Repeater {
            model: root.next

            Row {
                required property var modelData
                anchors.verticalCenter: parent?.verticalCenter
                spacing: Look.space.xs

                Label {
                    role: "label"
                    color: Theme.primary
                    text: parent.modelData.key
                }
                Label {
                    role: "body"
                    color: Theme.onSurfaceVariant
                    text: parent.modelData.text
                }
            }
        }
    }
}
