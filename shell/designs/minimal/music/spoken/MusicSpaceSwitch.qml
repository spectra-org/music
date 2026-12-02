pragma ComponentBehavior: Bound

import QtQuick
import "../../../../core"
import "../../blocks"
import "../.."

// The libraries of a spoken section as small segments in its header
// ("Hörbücher | Hypno"); the selected one is filled. Shown only with two
// or more.
//   options: [{id, name}] ("" = the merged libraries); current: an id
//   picked(id)
Rectangle {
    id: root

    property var options: []
    property string current: ""

    signal picked(string id)

    implicitWidth: segs.implicitWidth + 2 * Look.stroke.ring
    implicitHeight: Look.control.sm - Look.space.sm
    radius: Look.radiusFull
    color: Theme.surfaceContainerHighest

    Row {
        id: segs
        anchors.centerIn: parent

        Repeater {
            model: root.options

            Rectangle {
                id: seg
                required property var modelData
                readonly property bool on: modelData.id === root.current
                width: Math.min(name.implicitWidth, 72) + 3 * Look.space.xs
                height: root.height - 2 * Look.stroke.ring
                radius: Look.radiusFull
                color: on ? Theme.primary : "transparent"
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.name
                Accessible.checked: on

                Label {
                    id: name
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, 72)
                    role: "caption"
                    color: seg.on ? Theme.onPrimary : Theme.onSurfaceVariant
                    elide: Text.ElideRight
                    text: seg.modelData.name
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.picked(seg.modelData.id)
                }
            }
        }
    }
}
