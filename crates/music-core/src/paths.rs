//! Where the music app keeps things (see `spectra_servicekit::paths`).

use std::path::PathBuf;

use spectra_servicekit::App;
pub use spectra_servicekit::env::{Env, env};
use spectra_servicekit::paths::beside_spectra_socket;
pub use spectra_servicekit::paths::{config_dir, spectra_config};

pub const APP: App = App {
    name: "music",
    bin: "spectra-music",
    bin_env: "SPECTRA_MUSIC",
    config_env: "SPECTRA_MUSIC_CONFIG",
    unit: "spectra-music.service",
};

/// The service's socket; `None` without `XDG_RUNTIME_DIR` (and no `SPECTRA_SOCKET`).
pub fn socket(env: Env) -> Option<PathBuf> {
    APP.socket(env)
}

/// `$XDG_STATE_HOME/spectra/music` (or `~/.local/state/…`).
pub fn state_dir(env: Env) -> Option<PathBuf> {
    APP.state_dir(env)
}

/// Where a waiting `spectra-music login` (the browser login) takes the
/// address the `spectramusic://` link handler hands back.
pub fn login_socket(env: Env) -> Option<PathBuf> {
    beside_spectra_socket(env, "-music-login", "spectra-music-login.sock")
}

/// The socket of a `spectra player` from before the service, only to take
/// over from one that still runs.
pub fn legacy_player_socket(env: Env) -> Option<PathBuf> {
    beside_spectra_socket(env, "-player", "spectra-player.sock")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn names() {
        let e = |k: &str| -> Option<OsString> {
            match k {
                "SPECTRA_SOCKET" => Some("/tmp/x/s".into()),
                "HOME" => Some("/h".into()),
                _ => None,
            }
        };
        assert_eq!(socket(&e), Some("/tmp/x/s-music".into()));
        assert_eq!(login_socket(&e), Some("/tmp/x/s-music-login".into()));
        assert_eq!(legacy_player_socket(&e), Some("/tmp/x/s-player".into()));
        assert_eq!(state_dir(&e), Some("/h/.local/state/spectra/music".into()));
    }
}
