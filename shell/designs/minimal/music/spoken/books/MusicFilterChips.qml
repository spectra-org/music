pragma ComponentBehavior: Bound

import QtQuick
import "../../../../../core"
import "../../../blocks"
import "../../.."

// A page's state chips with counts ("All 38", "In progress 3",
// …; the count quiet beside the name), the picked one in the accent.
//   chips: [{key, text, count (-1: none)}]; current; picked(key)
Row {
    id: root

    property var chips: []
    property string current: ""

    signal picked(string key)

    spacing: Look.space.xs

    Repeater {
        model: root.chips

        Chip {
            id: chip
            required property var modelData
            kind: root.current === modelData.key ? "accent" : "surface"
            text: modelData.text + ((modelData.count ?? -1) >= 0 ? "  " + modelData.count : "")

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.picked(chip.modelData.key)
            }
        }
    }
}
