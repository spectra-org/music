pragma ComponentBehavior: Bound

import Quickshell
import Quickshell.Hyprland
import QtQuick

// Where the music library shows: the screen it is open on, the widget's
// screens, and open, close and toggle per place. "window" is the music app
// process: the shell passes them on to it (MusicAppLink: over IPC, starting
// it when none runs); in the app the window comes here (windowRaise) or
// closes when it has the focus (windowToggle). "widget" gives the widget
// the keyboard; float, drawer and dock open on the screen asked for.
// Music owns one.
//   place, enabled, monitors: from state.music
//   app: this is the music app process (SPECTRA_MUSIC_APP=1, set by
//        shell/music-app.qml)
Scope {
    id: root

    property string place: "window"
    property bool enabled: false
    property var monitors: []
    readonly property bool app: Quickshell.env("SPECTRA_MUSIC_APP") === "1"
    // The shell with place "window": the app process shows the library.
    readonly property bool viaApp: !app && place === "window"

    // The screen the library is open on ("" = closed). With place "widget":
    // the widget on that screen has the keyboard. In the app: its window.
    property string openOn: ""

    function focusedScreen(): string {
        return Hyprland.focusedMonitor?.name ?? Quickshell.screens[0]?.name ?? "";
    }
    // Largest screen by area: the widget's monitor when none is resolved.
    readonly property string largestScreen: {
        let best = null;
        for (const s of Quickshell.screens) {
            if (best === null || s.width * s.height > best.width * best.height)
                best = s;
        }
        return best?.name ?? "";
    }
    function widgetOn(name: string): bool {
        if (!root.enabled || root.place !== "widget")
            return false;
        const l = root.monitors;
        return l.length > 0 ? l.includes(name) : name === largestScreen;
    }

    signal windowRaise
    signal windowToggle

    function openPanel(screen: string): void {
        if (viaApp) {
            link.call("open");
            return;
        }
        if (place === "window" && openOn !== "") {
            windowRaise();
            return;
        }
        if (place === "widget") {
            const on = Quickshell.screens.map(s => s.name).filter(n => widgetOn(n));
            if (on.length > 0)
                openOn = on.includes(screen) ? screen : on[0];
            return;
        }
        openOn = screen || focusedScreen();
    }
    function closePanel(): void {
        if (viaApp)
            link.call("close");
        openOn = "";
    }
    function togglePanel(screen: string): void {
        if (viaApp)
            link.call("toggle");
        else if (place === "window" && openOn !== "")
            windowToggle();
        else if (openOn !== "")
            closePanel();
        else
            openPanel(screen);
    }
    // In the shell a place change closes the library; the app closes itself
    // when the place is no longer "window" (MusicAppMain).
    onPlaceChanged: {
        if (!app)
            openOn = "";
    }
    // The app opens with its window shown.
    Component.onCompleted: {
        if (app)
            openOn = focusedScreen();
    }

    readonly property MusicAppLink link: MusicAppLink {}

    readonly property MusicShortcuts shortcuts: MusicShortcuts {
        app: root.app
        onToggleAsked: root.togglePanel(root.focusedScreen())
        onOpenAsked: root.openPanel(root.focusedScreen())
        onCloseAsked: root.closePanel()
        onQuitAsked: {
            if (root.app) {
                console.log("music: quit asked; the app ends");
                // Closed first, so the window writes where it was left.
                root.closePanel();
                Qt.callLater(Qt.quit);
            }
        }
    }
}
