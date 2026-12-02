import QtQuick
import "../../../../core"
import "../../blocks"
import "../.."

// Skip back or forward by seconds: the replay
// arrow (mirrored forward) with the seconds inside, as Material's
// replay_10/forward_30 (15 has no glyph of its own).
//   seconds: how far; forward: direction; size: "sm" | "md" | "lg"
//   clicked()
ButtonBase {
    id: root

    property int seconds: 15
    property bool forward: false
    property string size: "md"

    readonly property int _height: Look.control[size] ?? Look.control.md

    fill: "transparent"
    contentColor: Theme.onSurface
    implicitWidth: _height
    implicitHeight: _height
    Accessible.name: (forward ? "Forward " : "Back ") + seconds + " seconds"

    Icon {
        anchors.centerIn: parent
        name: "replay"
        size: root.size === "sm" ? Look.icon.md : Look.icon.lg
        color: root.contentColor
        transform: Scale {
            origin.x: (root.size === "sm" ? Look.icon.md : Look.icon.lg) / 2
            xScale: root.forward ? -1 : 1
        }
    }
    Label {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: 1
        role: "caption"
        color: root.contentColor
        text: String(root.seconds)
    }
}
