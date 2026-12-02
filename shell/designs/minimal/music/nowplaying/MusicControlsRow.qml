import QtQuick
import "../.."
import ".."

// The own player's controls row, as the media widget's:
// the buttons at the start, the volume glyph and a short slider at the
// end (YT Music's player bar), no separate volume row. Set the width.
//   full, size: as MusicControls
Item {
    id: root

    property bool full: true
    property string size: "lg"

    implicitHeight: Math.max(controls.implicitHeight, volume.height)

    MusicControls {
        id: controls
        anchors.verticalCenter: parent.verticalCenter
        full: root.full
        size: root.size
        spacing: Look.space.xs
    }
    MusicVolume {
        id: volume
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(Look.mediaVolumeMin, Math.min(Look.mediaVolumeMax, root.width - controls.width - Look.spacing))
    }
}
