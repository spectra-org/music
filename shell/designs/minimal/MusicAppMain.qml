import Quickshell
import QtQuick
import "../../core"
import "../../modules/music"
import "music"

// The music app process's design root: the library in its app window.
// First makes sure it is the only app (MusicAppLink.claim(): an older one
// is raised and this one quits). `[music] close = "hide"` keeps the window,
// pages and caches on close so reopening is instant; "quit" ends the process.
// Playback goes on in the service, which the app starts when none answers.
Scope {
    id: root

    property bool mine: false
    property bool wasOpen: false

    MusicAppLink {
        id: link
        onClaimed: root.mine = true
        Component.onCompleted: claim()
    }

    readonly property bool open: Music.openOn !== ""
    // Made on the first open, then kept (hidden while closed).
    property bool made: false
    // The screen it last opened on: kept while closed, since a screen
    // change on a shown Quickshell window maps it again.
    property string lastOn: ""

    LazyLoader {
        active: root.mine && root.made
        MusicWindow {
            open: root.open
            // Without Hyprland the desktop picks the output (a set screen only
            // misleads its first size and scale).
            screen: Quickshell.env("HYPRLAND_INSTANCE_SIGNATURE") ? (Quickshell.screens.find(s => s.name === root.lastOn) ?? Quickshell.screens[0]) : null
        }
    }

    onOpenChanged: {
        if (open) {
            wasOpen = true;
            lastOn = Music.openOn;
            made = true;
        } else if (wasOpen && Music.closeMode === "quit")
            // Let the window write where it was left first (it does so on
            // the same change, synchronously).
            Qt.callLater(Qt.quit);
    }
    Component.onCompleted: {
        wasOpen = open;
        made = open;
        lastOn = Music.openOn;
        MusicLink.autoStart = true;
        // music.toml [theme] / [look], only while Spectra writes no
        // theme.json: the service keeps them in music/theme.json.
        ThemeFile.fallback = Paths.stateDir + "/music/theme.json";
    }
    readonly property bool elsewhere: MusicLink.state !== null && Music.place !== "window"
    onElsewhereChanged: {
        if (elsewhere) {
            console.log("music: place is no longer \"window\"; the app quits");
            Qt.quit();
        }
    }
}
