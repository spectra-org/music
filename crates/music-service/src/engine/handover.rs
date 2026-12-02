//! A handover without a gap. The old player keeps its mpv playing
//! after it gave up the socket and MPRIS (`Linger`), with a marker file
//! `handover.wait` beside `player.json`; the new one loads the track paused
//! where the old one will be, and once mpv has it ready (`playback-restart`)
//! seeks to the position of that moment, plays and removes the marker; the
//! old one sees it gone and stops. A new player that does not carry on
//! removes the marker at start; the old one gives up after `LINGER_MAX`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use spectra_rt::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::player::{PlayerCmd, PlayerEvent};

const MARKER: &str = "handover.wait";
/// The old player plays on at most this long.
pub const LINGER_MAX: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(25);

fn marker(dir: &Path) -> PathBuf {
    dir.join(MARKER)
}

/// The old player is about to linger.
pub fn mark(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(marker(dir), b"");
}

/// An old player is lingering.
pub fn waiting(dir: &Path) -> bool {
    marker(dir).exists()
}

/// The new player plays (or won't carry on): the old one may stop.
pub fn release(dir: &Path) {
    let _ = std::fs::remove_file(marker(dir));
}

/// Where the old player is now: saved at `pos` seconds at unix ms `at`.
pub fn position(pos: f64, at: u64, now: u64) -> f64 {
    pos.max(0.0) + now.saturating_sub(at) as f64 / 1000.0
}

/// An old player's mpv, playing on after the player quit.
pub struct Linger {
    pub dir: PathBuf,
    pub player: UnboundedSender<PlayerCmd>,
    pub events: UnboundedReceiver<PlayerEvent>,
}

impl Linger {
    /// Plays on until the new player releases it, the track ends or
    /// changes, mpv dies, or `LINGER_MAX`; then stops mpv.
    pub async fn wait(mut self) {
        let until = spectra_rt::time::Instant::now() + LINGER_MAX;
        // Events stop coming when nobody sends them any more (a fake player).
        let mut events = true;
        loop {
            if !waiting(&self.dir) || spectra_rt::time::Instant::now() >= until {
                break;
            }
            spectra_rt::select! {
                e = self.events.recv(), if events => match e {
                    Some(PlayerEvent::Started(_) | PlayerEvent::Idle | PlayerEvent::Died(_)) => break,
                    Some(_) => {}
                    None => events = false,
                },
                () = spectra_rt::time::sleep(POLL) => {}
            }
        }
        let _ = self.player.send(PlayerCmd::Stop);
        // A moment for mpv to take it before the channel (and mpv) goes.
        spectra_rt::time::sleep(Duration::from_millis(50)).await;
        release(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_moves_on_from_the_save() {
        assert_eq!(position(10.0, 1_000, 3_500), 12.5);
        assert_eq!(position(-1.0, 1_000, 900), 0.0);
    }

    #[spectra_rt::test]
    async fn linger_stops_once_released() {
        let d = tempfile::tempdir().unwrap();
        mark(d.path());
        assert!(waiting(d.path()));
        let (tx, mut cmds) = spectra_rt::sync::mpsc::unbounded_channel();
        let (_ev_tx, events) = spectra_rt::sync::mpsc::unbounded_channel();
        let l = Linger {
            dir: d.path().to_path_buf(),
            player: tx,
            events,
        };
        let h = spectra_rt::spawn(l.wait());
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        assert!(cmds.try_recv().is_err(), "plays on while waited for");
        release(d.path());
        h.await.unwrap();
        assert_eq!(cmds.try_recv().unwrap(), PlayerCmd::Stop);
    }
}
