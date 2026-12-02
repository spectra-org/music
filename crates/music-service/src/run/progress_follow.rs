//! Following the provider's progress (another device listened): every
//! `[music.spoken] progress_refresh_s` while nothing spoken plays here, and
//! when a Continue listening list is asked (the app opened), the progress
//! of every account that has it is read; what is newer than the store goes
//! in (lists asked again) and to the player, which moves a paused book
//! there. ABS pushes `user_item_progress_updated` only over socket.io,
//! which needs a client of its own: polling instead.

use std::time::Duration;

use spectra_music_core::model::MediaProgress;

use super::*;
use crate::source::Progress;

/// A Continue listening list asks again only when the last read is older.
const ON_OPEN_AFTER: Duration = Duration::from_secs(15);

impl Worker {
    fn refresh_every(&self) -> Option<Duration> {
        let s = self.cfg.spoken.progress_refresh_s;
        (s > 0).then(|| Duration::from_secs(s as u64))
    }

    /// The next read, `progress_refresh_s` from now (off: none).
    pub(super) fn plan_progress(&mut self) {
        self.progress_at = self.refresh_every().map(|d| Instant::now() + d);
    }

    /// A Continue listening list: read now unless just read.
    pub(super) fn progress_soon(&mut self) {
        if self
            .progress_read
            .is_none_or(|t| t.elapsed() >= ON_OPEN_AFTER)
        {
            self.read_progress();
        }
    }

    fn spoken_playing(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| p.playing && !p.track.media.is_music())
    }

    /// Reads every account's progress (not while a book plays here: its
    /// own reports are the newest).
    pub(super) fn read_progress(&mut self) {
        self.plan_progress();
        if self.progress_reading || self.spoken_playing() {
            return;
        }
        let Some(fleet) = self.source.clone() else {
            return;
        };
        let members: Vec<_> = fleet
            .members()
            .iter()
            .filter(|m| m.progress().is_some())
            .cloned()
            .collect();
        if members.is_empty() {
            return;
        }
        self.progress_reading = true;
        self.progress_read = Some(Instant::now());
        let tx = self.tx.clone();
        spectra_rt::spawn(async move {
            let mut list = Vec::new();
            for m in members {
                // Offline or refused: next time.
                if let Ok(mut l) = m.all().await {
                    list.append(&mut l);
                }
            }
            let _ = tx.send(Msg::ServerProgress { list });
        });
    }

    pub(super) fn on_server_progress(&mut self, list: Vec<(String, MediaProgress)>) {
        self.progress_reading = false;
        let newer = {
            let mut l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
            l.newer_progress(&list)
        };
        match newer {
            Ok(n) if !n.is_empty() => {
                self.spoken_rev += 1;
                self.send_player(ToPlayer::ServerProgress { list: n });
            }
            Ok(_) => {}
            Err(e) => eprintln!("music: library store: {e}"),
        }
    }
}
