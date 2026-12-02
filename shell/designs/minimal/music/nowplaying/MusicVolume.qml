import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The own player's volume (mpv's, not the system's), in the media
// widget's style: a glyph that shows the level and mutes on a click
// (a second click restores it), then the slider. Drag sets it (sent at
// most every 80 ms), the wheel steps 5.
Slider {
    id: root

    property real pending: -1
    property int unmuteTo: 50

    readonly property real level: pending >= 0 ? pending : Music.volume / 100

    height: Look.mediaSeekHeight
    orientation: Qt.Horizontal
    thickness: Look.mediaTrack
    icon: level < 0.01 ? "volume_off" : level < 0.5 ? "volume_down" : "volume_up"
    accent: level < 0.01 ? Theme.outline : Theme.primary
    interactive: Music.player !== null
    iconInteractive: Music.player !== null
    value: level
    Accessible.role: Accessible.Slider
    Accessible.name: "Volume"
    onMoved: v => {
        pending = v;
        if (!send.running)
            send.start();
    }
    onStepped: dir => Music.setVolume(Music.volume + 5 * dir)
    onIconClicked: {
        if (Music.volume > 0) {
            unmuteTo = Music.volume;
            Music.setVolume(0);
        } else
            Music.setVolume(unmuteTo > 0 ? unmuteTo : 50);
    }
    onPressedChanged: {
        if (!pressed && pending >= 0) {
            Music.setVolume(pending * 100);
            settle.restart();
        }
    }

    Timer {
        id: send
        interval: 80
        onTriggered: {
            if (root.pending >= 0)
                Music.setVolume(root.pending * 100);
        }
    }
    Timer {
        id: settle
        interval: 1000
        onTriggered: root.pending = -1
    }
}
