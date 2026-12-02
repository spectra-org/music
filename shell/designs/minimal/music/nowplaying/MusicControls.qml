import QtQuick
import "../../../../core"
import "../../../../modules/music"
import "../../blocks"
import "../.."
import ".."

// The own player's controls: shuffle, previous, play (wide), next, repeat
// (off, all, one); shuffle and repeat lit in primary when on. Shuffle only
// with [music] shuffle_button. MusicControlsRow adds the volume at the end.
// A book or a podcast episode: chapter back, skip back, play, skip
// forward, chapter next (books with chapters only), no shuffle or repeat.
//   full:     with shuffle and repeat (false: previous, play, next)
//   size:     the play button's size ("lg" | "md")
//   balanced: when centred, an empty slot of repeat's width takes
//             shuffle's place while it is off, so play stays centred
Row {
    id: root

    property bool full: true
    property string size: "lg"
    property bool balanced: false

    readonly property bool spoken: Music.spoken.active
    readonly property bool chapters: spoken && Music.spoken.chapters.length > 1

    spacing: Look.space.sm

    IconButton {
        anchors.verticalCenter: parent.verticalCenter
        visible: root.full && Music.shuffleButton && !root.spoken
        kind: "plain"
        icon: "shuffle"
        iconFilled: Music.shuffle
        contentColor: Music.shuffle ? Theme.primary : Theme.onSurfaceVariant
        accessibleName: Music.shuffle ? "Shuffle off" : "Shuffle"
        onClicked: Music.setShuffle(!Music.shuffle)
    }
    // Balances repeat while shuffle is off (centred rows only).
    Item {
        visible: root.full && root.balanced && !Music.shuffleButton && !root.spoken
        width: repeat.width
        height: 1
    }
    IconButton {
        anchors.verticalCenter: parent.verticalCenter
        visible: !root.spoken || root.chapters
        kind: root.spoken ? "plain" : "tonal"
        icon: "skip_previous"
        iconFilled: true
        accessibleName: root.spoken ? "Previous chapter" : "Previous"
        onClicked: root.spoken ? Music.chapterStep(-1) : Music.prev()
    }
    MusicSkipButton {
        anchors.verticalCenter: parent.verticalCenter
        visible: root.spoken
        seconds: Music.spoken.skips[0]
        onClicked: Music.skipBack()
    }
    IconButton {
        anchors.verticalCenter: parent.verticalCenter
        size: root.size
        wide: true
        kind: "filled"
        icon: Music.playing ? "pause" : "play_arrow"
        accessibleName: Music.playing ? "Pause" : "Play"
        onClicked: Music.playPause()
    }
    MusicSkipButton {
        anchors.verticalCenter: parent.verticalCenter
        visible: root.spoken
        seconds: Music.spoken.skips[1]
        forward: true
        onClicked: Music.skipForward()
    }
    IconButton {
        anchors.verticalCenter: parent.verticalCenter
        visible: !root.spoken || root.chapters
        kind: root.spoken ? "plain" : "tonal"
        icon: "skip_next"
        iconFilled: true
        accessibleName: root.spoken ? "Next chapter" : "Next"
        onClicked: root.spoken ? Music.chapterStep(1) : Music.next()
    }
    IconButton {
        id: repeat
        anchors.verticalCenter: parent.verticalCenter
        visible: root.full && !root.spoken
        kind: "plain"
        icon: Music.repeat === "one" ? "repeat_one" : "repeat"
        contentColor: Music.repeat !== "off" ? Theme.primary : Theme.onSurfaceVariant
        accessibleName: "Repeat: " + Music.repeat
        onClicked: Music.cycleRepeat()
    }
}
