//@ pragma UseQApplication
// The music app: `qs -p shell/music-app.qml`. Its own Quickshell
// process, so a shell restart or crash never closes it, and it needs no
// Spectra: it talks to the music service and starts it when none answers.
// The shared kit comes from the QML kit (spectra-org/kit/qml) through the links in this
// directory. Its own app id is the Hyprland class (matches
// spectra-music.desktop, so it shows as the music app, not as the shell);
// SPECTRA_MUSIC_APP tells the music module it is the app.
//@ pragma Env QT_QPA_PLATFORMTHEME=gtk3
//@ pragma Env SPECTRA_MUSIC_APP=1
//@ pragma AppId spectra-music
//@ pragma ShellId spectra-music
import Quickshell
import QtQuick

ShellRoot {
    LazyLoader {
        active: true
        source: "designs/" + (Quickshell.env("SPECTRA_DESIGN") || "minimal") + "/MusicAppMain.qml"
    }
}
