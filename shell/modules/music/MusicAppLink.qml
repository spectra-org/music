import "../windows"

// The music app process: `qs -p shell/music-app.qml`, its own
// Quickshell instance (ShellId spectra-music, IPC target `musicapp`).
// AppLink (modules/windows) does the work: call(verb) from the shell,
// claim() in the app. Data only.
AppLink {
    name: "music"
}
