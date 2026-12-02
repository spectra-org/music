import Quickshell
import Quickshell.Io
import Quickshell.Hyprland
import QtQuick
import QtQml.Models

// spectra:music and `qs ipc call music toggle | open | close`: open, close
// or toggle the library on the focused screen. Music owns one. In the music
// app process: no global shortcut (the shell has it) and the IPC target is
// `musicapp`, which the shell calls (MusicAppLink); only it has `quit`.
Scope {
    id: root

    property bool app: false

    signal toggleAsked
    signal openAsked
    signal closeAsked
    signal quitAsked

    Instantiator {
        model: root.app ? 0 : 1

        GlobalShortcut {
            appid: "spectra"
            name: "music"
            description: "Toggle the music library"
            onPressed: root.toggleAsked()
        }
    }

    IpcHandler {
        target: root.app ? "musicapp" : "music"

        function toggle(): void {
            root.toggleAsked();
        }
        function open(): void {
            root.openAsked();
        }
        function close(): void {
            root.closeAsked();
        }
        function quit(): void {
            if (root.app)
                root.quitAsked();
        }
    }
}
