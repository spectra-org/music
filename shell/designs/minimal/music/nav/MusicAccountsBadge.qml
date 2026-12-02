import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."

// The accounts state over an accounts button: a turning arc around it
// while any account syncs, a red dot at its corner on a problem. Fills its
// parent (the button).
Item {
    id: root

    anchors.fill: parent

    Ring {
        id: arc
        visible: MusicAccounts.syncing && MusicAccounts.problems.length === 0
        anchors.centerIn: parent
        size: Math.min(root.width, root.height)
        thickness: Look.stroke.ring
        value: 0.3
        track: "transparent"

        RotationAnimator on rotation {
            running: arc.visible && Music.fakeInfo === null
            from: 0
            to: 360
            duration: 1400
            loops: Animation.Infinite
        }
    }
    Rectangle {
        visible: MusicAccounts.problems.length > 0
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: Look.space.xs
        width: Look.space.sm + Look.space.xs / 2
        height: width
        radius: width / 2
        border.width: Look.stroke.hairline
        border.color: Look.surfaceColor("normal")
        color: Theme.error
    }
}
