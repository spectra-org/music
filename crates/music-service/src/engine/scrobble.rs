//! Scrobbles: listening time towards a submission, sent straight to
//! the server so they work with the daemon down.

use super::*;

/// Listening time towards a scrobble: submitted at half the track or
/// 4 minutes, whichever comes first; tracks under 30 s are not submitted.
pub(super) struct Scrobble {
    pub(super) id: String,
    pub(super) album_id: Option<String>,
    pub(super) at_ms: u64,
    pub(super) played: Duration,
    pub(super) since: Option<Instant>,
    pub(super) need: Option<Duration>,
    pub(super) done: bool,
}

impl Scrobble {
    pub(super) fn need(duration_s: f64) -> Option<Duration> {
        (duration_s >= 30.0).then(|| Duration::from_secs_f64((duration_s / 2.0).min(240.0)))
    }

    pub(super) fn pause(&mut self) {
        if let Some(s) = self.since.take() {
            self.played += s.elapsed();
        }
    }

    pub(super) fn resume(&mut self) {
        if self.since.is_none() {
            self.since = Some(Instant::now());
        }
    }

    pub(super) fn due(&self) -> Option<Instant> {
        let (need, since) = (self.need?, self.since?);
        (!self.done).then(|| since + need.saturating_sub(self.played))
    }
}

impl Engine {
    pub(super) fn start_scrobble(&mut self) {
        if !self.rules().scrobble {
            return;
        }
        let Some(e) = self.queue.current() else {
            return;
        };
        let (id, secs) = (e.track.item.id.clone(), e.track.item.duration as f64);
        let album_id = e.track.item.album_id.clone();
        let at_ms = self.now();
        let mut s = Scrobble {
            id: id.clone(),
            album_id,
            at_ms,
            played: Duration::ZERO,
            since: None,
            need: Scrobble::need(secs),
            done: false,
        };
        if self.playing {
            s.resume();
        }
        self.scrobble = Some(s);
        self.send_scrobble(id, at_ms, false);
    }

    /// Straight to the server: works with the daemon down.
    pub(super) fn send_scrobble(&self, id: String, at_ms: u64, submission: bool) {
        let Some(src) = self.source.clone() else {
            return;
        };
        spectra_rt::spawn(async move {
            if let Err(e) = src.scrobble(&id, at_ms, submission).await
                && !e.offline()
            {
                eprintln!("music: scrobble: {}", e.kind());
            }
        });
    }

    pub(super) fn scrobble_due(&mut self) {
        let Some(s) = &mut self.scrobble else {
            return;
        };
        s.done = true;
        let (id, at, album) = (s.id.clone(), s.at_ms, s.album_id.clone());
        let id_for_store = id.clone();
        self.send_scrobble(id, at, true);
        if let Some(album) = album {
            self.to_daemon(FromPlayer::Played {
                album,
                track: Some(id_for_store),
            });
        }
    }
}
