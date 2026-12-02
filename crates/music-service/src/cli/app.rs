//! `spectra-music app` (082, 083): the music app is its own Quickshell
//! process, `qs -p <app dir>/music-app.qml` (shell in the repo,
//! share/spectra-music/shell in the package), asked over IPC target
//! `musicapp` or started detached. The work is the kit's (spectra-qsapp,
//! 103); this is the music app's spec.

pub const SPEC: spectra_qsapp::Spec = spectra_qsapp::Spec {
    name: "music app",
    entry: "music-app.qml",
    target: "musicapp",
    shell_id: "spectra-music",
    shell_dir_env: "SPECTRA_MUSIC_SHELL_DIR",
    beside: &["../share/spectra-music/shell", "../../shell"],
    fallback: "shell",
    service_env: "SPECTRA_MUSIC",
};
