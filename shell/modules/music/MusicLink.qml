pragma Singleton

import Quickshell
import QtQuick
import "../../core"

// The music module's own connection to `spectra-music` (ServiceLink), in
// the app and the shell alike, so the music app needs no Spectra daemon.
// Messages: docs/protocol.md. Data only.
//   state:   the last {type: "state", music} (null while not connected)
//   send(obj), connected
//   autoStart: start the service when none answers (the app; the shell
//              leaves that to the daemon), and ensure() on use
//   stopped:   the service said `bye` (quit on purpose): not started again
//              on its own, only by ensure()
Singleton {
    id: root

    readonly property bool connected: link.connected
    property var state: null
    property bool autoStart: false
    property bool stopped: false
    // A start was asked for lately (shows as connecting, not as missing).
    readonly property bool starting: link.starting

    signal hello
    signal musicResult(var msg)
    signal musicCover(var msg)
    signal musicDone(var msg)
    signal musicRaise

    function send(obj: var): void {
        link.send(obj);
    }

    // Starts the service unless it answers or a start is under way.
    function ensure(): void {
        if (link.start())
            stopped = false;
    }

    ServiceLink {
        id: link
        app: "music"
        binEnv: "SPECTRA_MUSIC"
        client: Quickshell.env("SPECTRA_MUSIC_APP") === "1" ? "app" : "shell"
        retryMs: starting ? 250 : 2000
        onHello: ok => {
            if (ok)
                root.hello();
        }
        onLost: root.state = null
        onRetried: {
            if (root.autoStart && !root.stopped)
                root.ensure();
        }
        onMessage: msg => {
            if (msg.type === "state")
                root.state = msg;
            else if (msg.type === "music_result")
                root.musicResult(msg);
            else if (msg.type === "music_cover")
                root.musicCover(msg);
            else if (msg.type === "music_done")
                root.musicDone(msg);
            else if (msg.type === "music_raise")
                root.musicRaise();
            else if (msg.type === "bye")
                root.stopped = true;
        }
    }
}
