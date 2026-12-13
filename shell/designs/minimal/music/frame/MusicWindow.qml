import Quickshell
import QtQuick
import "../../../../modules/music"
import "../.."
import ".."
import "../../../../core"

// The music library as an app window (`[music] place = "window"`):
// AppWindow titled "Spectra Music" with MusicApp, wide from
// MusicLook.narrow. Float opens it at MusicLook.floatSize, at most
// MusicLook.floatShare of the monitor. spectra:music while it is open:
// focused, it closes; else it comes to the current workspace and takes
// the focus (open and MPRIS Raise: always the latter). Esc never closes
// it: it goes through MusicApp's chain and then does nothing. Closing
// hides it with `[music] close = "hide"` (MusicAppMain keeps it and its
// pages); it reopens the way it was left (music/window.json in the state
// dir). Closing never stops playback (the service plays).
//   screen: the screen it opens on (sizes it; Hyprland puts it on the
//           focused monitor)
AppWindow {
    id: win

    title: "Spectra Music"
    mode: Music.windowMode
    memory: Paths.stateDir + "/music/window.json"
    escCloses: false
    decorations: Music.decorations
    preferred: Qt.size(Math.round(Math.min(MusicLook.floatSize.w, (screen?.width ?? MusicLook.floatSize.w) * MusicLook.floatShare)), Math.round(Math.min(MusicLook.floatSize.h, (screen?.height ?? MusicLook.floatSize.h) * MusicLook.floatShare)))
    minimum: Qt.size(MusicLook.windowMin.w, MusicLook.windowMin.h)
    onCloseRequested: Music.closePanel()

    Connections {
        target: Music

        function onWindowRaise() {
            win.hypr.raise();
        }
        function onWindowToggle() {
            if (win.hypr.focused || !win.hypr.found)
                Music.closePanel();
            else
                win.hypr.raise();
        }
    }

    // Esc at the top of its chain (closeRequested) does nothing here.
    MusicApp {
        place: "window"
        anchors.fill: parent
        backdrop: win.color
        shown: win.visible
        focus: true
        dpr: win.screen?.devicePixelRatio ?? 1
    }
}
