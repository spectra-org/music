//! `spectra-music handover`: the systemd unit's `ExecReload`. A new
//! service from this binary's package takes over and plays on.
//!
//! So a switch never stops the music:
//! - It starts the new service and exits at once: the new one waits until
//!   it was reparented to the user manager before it claims the unit's main
//!   process (`service/notify.rs`), so systemd waits for it on a stop
//!   instead of killing it outright.
//! - A service of this very build already there: nothing to do. A switch
//!   reloads the unit, and the restarted daemon (and the shell) may ask for
//!   the same hand-over within a second; each one is a seam in the music.
//!   `spectra-music restart` (`force`) always goes ahead (mpv starts again).
//! - The new one gets `--replace <pid>`: by the time it runs, another
//!   take-over may have done the job (it then exits).

use std::path::{Path, PathBuf};

use anyhow::Context;
use spectra_music_core::launch::{self, Diff};

use super::control::{Paths, holder};

/// `<socket>.restart`: the next `handover` goes ahead on the same build.
fn marker(sock: &Path) -> PathBuf {
    let mut p = sock.as_os_str().to_owned();
    p.push(".restart");
    p.into()
}

/// `restart` through systemd: the reload it causes is meant (same build too).
pub fn force(sock: &Path) {
    let _ = std::fs::write(marker(sock), b"");
}

/// Whether a hand-over to `ours` is worth it.
fn needed(theirs: Option<&launch::Build>, ours: &launch::Build, forced: bool) -> bool {
    forced || theirs.is_none_or(|t| launch::compare(ours, t) != Diff::Same)
}

pub async fn run(p: &Paths) -> anyhow::Result<()> {
    let forced = std::fs::remove_file(marker(&p.socket)).is_ok();
    // The package's own `spectra-music` (its wrapper sets mpv's PATH),
    // never an inherited SPECTRA_MUSIC of an older install.
    let none = |_: &str| -> Option<std::ffi::OsString> { None };
    let bin = launch::service_binary(&none, launch::own_dir().as_deref());
    let now = holder(&p.socket).await?;
    let ours = launch::Build::of_binary(&bin);
    if !needed(now.as_ref().map(|(_, b)| b), &ours, forced) {
        let pid = now.map(|(pid, _)| pid).unwrap_or_default();
        println!("The music service (pid {pid}) is this build already; nothing to hand over.");
        return Ok(());
    }
    // 0: nobody there (between two services): whoever took the socket
    // meanwhile is left alone.
    let replace = now.map_or(0, |(pid, _)| pid).to_string();
    let args = ["serve", "--take-over", "--replace", &replace];
    let pid = launch::spawn_detached(&bin, &args, &p.log).context("starting the music service")?;
    println!("A new music service (pid {pid}) takes over.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(exe: &str, id: &str) -> launch::Build {
        launch::Build {
            exe: exe.into(),
            id: id.into(),
        }
    }

    #[test]
    fn hands_over_only_to_another_build_unless_forced() {
        let ours = b("/nix/store/new/bin/.spectra-music-wrapped", "1:2");
        assert!(needed(None, &ours, false), "nothing runs");
        let old = b("/nix/store/old/bin/.spectra-music-wrapped", "3:4");
        assert!(needed(Some(&old), &ours, false), "another install");
        assert!(!needed(Some(&ours), &ours, false), "this build already");
        assert!(needed(Some(&ours), &ours, true), "restart: forced");
        let unknown = b("", "");
        assert!(
            needed(Some(&unknown), &ours, false),
            "an old service: unknown"
        );
    }

    #[test]
    fn the_marker_sits_beside_the_socket() {
        let t = tempfile::tempdir().unwrap();
        let s = t.path().join("spectra-music.sock");
        force(&s);
        assert!(t.path().join("spectra-music.sock.restart").exists());
    }
}
