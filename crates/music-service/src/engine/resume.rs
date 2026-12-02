//! Resuming a book or an episode: first where the provider says the
//! listener is, when that is newer than this device's and elsewhere
//! (another device listened), then smart rewind by how long it was paused.
//! Nothing jumps while it plays here; an older position of this device
//! never overwrites a newer one of the provider.

use spectra_music_core::model::MediaProgress;

use super::*;
use crate::source::Progress;

/// How long a resume waits for the provider's progress (offline: as it is).
const CHECK_WAIT: Duration = Duration::from_secs(3);
/// Positions closer than this are the same.
pub(super) const SAME_S: f64 = 1.0;
/// A report this soon after the listener did something here needs no
/// look at the provider first.
const FRESH_MS: u64 = 5_000;

/// The provider's progress for a resume of entry `uid`.
pub struct Checked {
    uid: u64,
    r: Option<MediaProgress>,
}

impl Engine {
    /// When the listener last did something here (now while it plays).
    pub(super) fn local_at(&self) -> u64 {
        if self.loaded && self.playing {
            self.now()
        } else {
            self.spoken.local_at
        }
    }

    /// Played or paused here: the time of the pause (for smart rewind), and
    /// this device's progress is the newest now.
    pub(super) fn mark_local(&mut self, play: bool) {
        if self.current_spoken().is_none() {
            return;
        }
        let now = self.now();
        self.spoken.local_at = now;
        self.spoken.paused_at = (!play).then_some(now);
    }

    /// Resume a paused book or episode: the provider's progress first.
    pub(super) fn resume_spoken(&mut self) {
        let Some((uid, id, _)) = self.current_spoken() else {
            return;
        };
        if self.spoken.checking == Some(uid) {
            return;
        }
        let Some(src) = self.source.clone() else {
            self.resume_here();
            return;
        };
        self.spoken.checking = Some(uid);
        let tx = self.fresh_tx.clone();
        spectra_rt::spawn(async move {
            let r = spectra_rt::time::timeout(CHECK_WAIT, src.progress_of(&id))
                .await
                .ok()
                .and_then(Result::ok)
                .flatten();
            let _ = tx.send(Checked { uid, r });
        });
    }

    pub(super) fn on_checked(&mut self, c: Checked) {
        if self.spoken.checking != Some(c.uid) {
            return;
        }
        self.spoken.checking = None;
        if !self.loaded || self.current_spoken().map(|s| s.0) != Some(c.uid) {
            return;
        }
        if let Some(p) = c.r {
            self.follow_server(&p);
        }
        self.resume_here();
    }

    /// Unpause, back by smart rewind (reported like a seek).
    fn resume_here(&mut self) {
        if let Some(at) = self.spoken.paused_at.take() {
            let paused = self.now().saturating_sub(at);
            let here = self.position_now();
            let to = self
                .spoken
                .opened
                .as_ref()
                .and_then(|(_, o)| self.spoken.rewind.resume_at(here, paused, &o.chapters));
            if let Some(to) = to {
                let _ = self.seek(to);
            }
        }
        self.send(PlayerCmd::Pause(false));
        self.mark_playing(true);
    }

    /// The provider's progress of the current entry: newer than this
    /// device's and somewhere else, it is where the listener is (paused or
    /// not loaded only). True: moved.
    pub(super) fn follow_server(&mut self, p: &MediaProgress) -> bool {
        if (self.loaded && self.playing) || p.finished || p.updated <= self.spoken.local_at {
            return false;
        }
        let to = p.position.max(0.0);
        if (to - self.position_now()).abs() < SAME_S {
            return false;
        }
        if self.loaded {
            self.send(PlayerCmd::Seek(to));
            self.seeked = Some((to * 1e6) as i64);
        } else if let Some(r) = &mut self.restore_at {
            *r = to;
        } else {
            return false;
        }
        self.position = to;
        self.set_anchor(to);
        self.spoken.local_at = p.updated;
        self.spoken.paused_at = Some(p.updated);
        true
    }

    /// `ServerProgress` from the library side.
    pub(super) fn on_server_progress(&mut self, list: &[(String, MediaProgress)]) {
        let Some((_, id, _)) = self.current_spoken() else {
            return;
        };
        if let Some((_, p)) = list.iter().find(|(i, _)| *i == id) {
            self.follow_server(p);
        }
    }

    /// Where a freshly opened session starts: this device's `start` (a
    /// restored queue) unless the provider's is newer, back by smart rewind
    /// when it plays at once; paused, the rewind waits for the resume.
    pub(super) fn opened_start(
        &mut self,
        start: f64,
        o: &crate::source::Opened,
        play: bool,
    ) -> f64 {
        let server_newer = o.updated > self.spoken.local_at && (o.position - start).abs() >= SAME_S;
        let (at, since) = if start > 1.0 && !server_newer {
            let since = self.spoken.paused_at.unwrap_or(self.spoken.local_at);
            (start, since)
        } else {
            (o.position, o.updated)
        };
        if since == 0 {
            return at;
        }
        self.spoken.local_at = since;
        if !play {
            self.spoken.paused_at = Some(since);
            return at;
        }
        self.spoken.paused_at = None;
        let paused = self.now().saturating_sub(since);
        self.spoken
            .rewind
            .resume_at(at, paused, &o.chapters)
            .unwrap_or(at)
    }

    /// A report while nothing plays here and nothing was done here for a
    /// while: the provider's is looked at first (another device may have
    /// listened since).
    pub(super) fn needs_guard(&self) -> bool {
        !(self.loaded && self.playing) && self.now().saturating_sub(self.spoken.local_at) > FRESH_MS
    }
}

/// The provider's progress when it is newer than `mine` and elsewhere.
pub(super) async fn newer_on_server(
    src: &dyn Progress,
    id: &str,
    mine: &MediaProgress,
) -> Option<MediaProgress> {
    let s = src.progress_of(id).await.ok().flatten()?;
    (s.updated > mine.updated && (s.position - mine.position).abs() >= SAME_S).then_some(s)
}
