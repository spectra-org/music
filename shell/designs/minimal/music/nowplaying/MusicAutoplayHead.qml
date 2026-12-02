import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The "Autoplay" divider in up next: above autoplay's suggestions
// (dimmed rows that start once the queue ends). With `toggle` (the
// panel, which has no queue header) a switch turns autoplay on or off,
// and the line shows while it is off too. Set the width.
//   toggle: the switch at the end
Item {
    id: root

    property bool toggle: false

    height: Look.control.sm + Look.space.xs

    Row {
        x: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: "autoplay"
            size: Look.icon.sm
            color: Theme.onSurfaceVariant
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            color: Theme.onSurfaceVariant
            text: "AUTOPLAY"
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            color: Theme.outline
            text: Music.autoplay ? "· similar music" : "· off"
        }
    }
    Switch {
        visible: root.toggle
        anchors.right: parent.right
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        checked: Music.autoplay
        accessibleName: "Autoplay"
        onToggled: Music.setAutoplay(!Music.autoplay)
    }
}
