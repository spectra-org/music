//! Podcast and audiobook actions on the library side: a book
//! or an episode resolved for `play` from the store, `mark_played` (`id`,
//! `on`) sent to its provider and kept, and the progress the player reports
//! kept (so "continue listening" moves without a sync).

use spectra_music_core::model::MediaProgress;

use super::*;
use crate::library::spoken::{book_track, episode_track};
use crate::source::Progress;

impl Worker {
    /// A stored book or episode as a queue entry; a show: the episode to
    /// continue in it (Play on a show).
    pub(super) fn spoken_track(&self, id: &str) -> Option<Track> {
        let l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
        l.book(id)
            .map(|b| book_track(&b))
            .or_else(|| l.episode(id).map(|e| episode_track(&e)))
            .or_else(|| l.show_target(id).map(|e| episode_track(&e)))
    }

    pub(super) fn mark_played(&mut self, bus: &Bus, id: u64, a: MusicActionReq) {
        let (Some(target), Some(on)) = (a.id.clone(), a.on) else {
            return self.done(bus, id, &a.req, Err("bad_request"));
        };
        self.kick();
        let Some(src) = self.source.clone() else {
            return self.done(bus, id, &a.req, Err(self.unavailable()));
        };
        let duration = self
            .spoken_track(&target)
            .map_or(0.0, |t| t.item.duration as f64);
        let progress = MediaProgress {
            position: if on { duration } else { 0.0 },
            duration,
            finished: on,
            updated: self.now(),
            hidden: false,
        };
        let (tx, req) = (self.tx.clone(), a.req.clone());
        spectra_rt::spawn(async move {
            let r = src.report(&target, &progress).await.map_err(Fail::from);
            let _ = tx.send(Msg::Marked {
                id,
                req,
                target,
                progress,
                r,
            });
        });
    }

    pub(super) fn on_marked(
        &mut self,
        bus: &Bus,
        id: u64,
        req: Option<String>,
        target: String,
        progress: MediaProgress,
        r: Result<(), Fail>,
    ) {
        if let Err(f) = r {
            self.request_failed(&f);
            return self.done(bus, id, &req, Err(f.kind()));
        }
        let mut l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = l.set_progress(&target, &progress) {
            eprintln!("music: library store: {e}");
        }
        drop(l);
        self.spoken_rev += 1;
        self.done(bus, id, &req, Ok(()));
    }

    /// The player sent a book's or an episode's progress to its provider:
    /// the store keeps it.
    pub(super) fn on_spoken_progress(&mut self, id: &str, p: &MediaProgress) {
        let mut l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = l.set_progress(id, p) {
            eprintln!("music: library store: {e}");
        }
        drop(l);
        // Finished: continue listening moves on (lists asked again).
        if p.finished {
            self.spoken_rev += 1;
        }
    }
}

impl Worker {
    /// A book or an episode (the player's, or one in the store).
    pub(super) fn is_spoken(&self, id: &str) -> bool {
        let playing = self
            .player
            .as_ref()
            .is_some_and(|p| p.track.id == id && !p.track.media.is_music());
        playing || self.spoken_track(id).is_some()
    }
}
