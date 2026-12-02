//! Podcasts and audiobooks in the engine: a book or an
//! episode needs its provider's playback session before mpv can load it
//! (`Fleet::open`: the URL, where the listener was, the chapters); it
//! resumes there unless this device has a later position (a restored
//! queue). While it plays, progress goes to the provider every 10 s and at
//! once on pause and seek; the session is closed when another entry
//! plays, on stop and at the end (finished). Skips by the kind's seconds,
//! chapters back and forward.

use spectra_music_core::model::{MediaKind, MediaProgress};

use super::kinds::progress::{Reporter, snapshot};
use super::kinds::rewind::Rewind;
use super::resume;
use super::*;
use crate::source::{Opened, Progress};

/// Into a chapter this long, "previous chapter" restarts it.
const CHAPTER_RESTARTS_S: f64 = 3.0;

/// An open finished: for which entry, play or paused, from where.
pub struct OpenDone {
    uid: u64,
    play: bool,
    start: f64,
    r: crate::source::Res<Option<Opened>>,
}

#[derive(Default)]
pub struct Spoken {
    /// The session of the current entry (its uid).
    pub opened: Option<(u64, Opened)>,
    /// A session being opened: entry, play, start.
    pub opening: Option<(u64, bool, f64)>,
    /// The entry whose next episode was asked for.
    pub next_asked: Option<u64>,
    reporter: Reporter,
    /// `[music.spoken]` smart rewind.
    pub rewind: Rewind,
    /// The current entry was paused then (unix ms): rewound by how long
    /// when it resumes.
    pub paused_at: Option<u64>,
    /// When the listener last played, paused or moved the current entry
    /// here (unix ms; 0: never): its progress' time.
    pub local_at: u64,
    /// A resume waiting for the provider's progress (the entry's uid).
    pub checking: Option<u64>,
}

impl Engine {
    /// The current entry is a book or an episode.
    pub(super) fn current_spoken(&self) -> Option<(u64, String, MediaKind)> {
        let e = self.queue.current()?;
        let k = e.track.item.media;
        (k != MediaKind::Music).then(|| (e.uid, e.track.item.id.clone(), k))
    }

    /// Before loading the current entry: a spoken one without its session
    /// opens it first (true: wait for `on_opened`). The session of another
    /// entry is closed.
    pub(super) fn needs_open(&mut self, play: bool, start: f64) -> bool {
        let cur = self.current_spoken();
        if let Some((uid, _)) = &self.spoken.opened
            && cur.as_ref().map(|c| c.0) != Some(*uid)
        {
            self.close_session(false);
        }
        let Some((uid, id, _)) = cur else {
            return false;
        };
        if self.spoken.opened.as_ref().is_some_and(|o| o.0 == uid) {
            return false;
        }
        if let Some(o) = &mut self.spoken.opening
            && o.0 == uid
        {
            // Already opening: it starts as asked last.
            *o = (uid, play, start);
            return true;
        }
        let Some(src) = self.source.clone() else {
            return false;
        };
        self.spoken.opening = Some((uid, play, start));
        let tx = self.open_tx.clone();
        spectra_rt::spawn(async move {
            let r = src.open(&id).await;
            let _ = tx.send(OpenDone {
                uid,
                play,
                start,
                r,
            });
        });
        true
    }

    pub(super) fn on_opened(&mut self, d: OpenDone) {
        if self.spoken.opening.map(|o| o.0) != Some(d.uid) {
            return;
        }
        let (play, start) = self
            .spoken
            .opening
            .take()
            .map_or((d.play, d.start), |o| (o.1, o.2));
        let o = match d.r {
            Ok(Some(o)) => o,
            Ok(None) => Opened {
                url: self
                    .queue
                    .current()
                    .and_then(|e| self.source.as_ref().map(|s| s.stream_url(&e.track.item.id)))
                    .unwrap_or_default(),
                ..Default::default()
            },
            Err(e) => {
                eprintln!("music: playback session: {}", e.kind());
                self.playing = false;
                return;
            }
        };
        let at = self.opened_start(start, &o, play);
        self.spoken.opened = Some((d.uid, o));
        let _ = self.load_current(play, at);
    }

    /// The URL of entry `uid` from its session.
    pub(super) fn opened_url(&self, uid: u64) -> Option<String> {
        match &self.spoken.opened {
            Some((u, o)) if *u == uid => Some(o.url.clone()),
            _ => None,
        }
    }

    fn progress_now(&self, finished: bool) -> Option<(String, MediaProgress)> {
        let (uid, o) = self.spoken.opened.as_ref()?;
        let e = self.queue.entries().iter().find(|e| e.uid == *uid)?;
        let dur = if self.duration > 0.0 {
            self.duration
        } else {
            o.duration
        };
        let pos = if finished { dur } else { self.position_now() };
        Some((e.track.item.id.clone(), snapshot(pos, dur, self.local_at())))
    }

    fn send_progress(&self, id: String, p: MediaProgress, close: bool) {
        let guard = self.needs_guard();
        if !guard {
            self.to_daemon(FromPlayer::Progress {
                id: id.clone(),
                progress: p.clone(),
            });
        }
        let Some(src) = self.source.clone() else {
            return;
        };
        spectra_rt::spawn(async move {
            let mut p = p;
            if guard && let Some(s) = resume::newer_on_server(src.as_ref(), &id, &p).await {
                // Another device listened since: its position stays.
                if !close {
                    return;
                }
                p = s;
            }
            let r = if close {
                src.close(&id, &p).await
            } else {
                src.report(&id, &p).await
            };
            if let Err(e) = r
                && !e.offline()
            {
                eprintln!("music: progress: {}", e.kind());
            }
        });
    }

    /// Reported at once (pause, seek).
    pub(super) fn report_now(&mut self) {
        if !self.loaded {
            return;
        }
        if let Some((id, p)) = self.progress_now(false) {
            self.spoken.reporter.sent(self.now());
            self.send_progress(id, p, false);
        }
    }

    /// Every 10 s while a spoken entry plays (called each loop round).
    pub(super) fn maybe_report(&mut self) {
        let Some((_, _, kind)) = self.current_spoken() else {
            return;
        };
        let now = self.now();
        let playing = self.loaded && self.playing;
        if self.spoken.opened.is_some() && self.spoken.reporter.due(kind, playing, now) {
            self.report_now();
        }
    }

    /// The session ends (another entry, stop; `finished`: played to the end).
    pub(super) fn close_session(&mut self, finished: bool) {
        if let Some((id, p)) = self.progress_now(finished) {
            self.send_progress(id, p, true);
        }
        self.spoken.opened = None;
        self.spoken.reporter = Reporter::default();
        self.spoken.paused_at = None;
        self.spoken.local_at = 0;
        self.spoken.checking = None;
    }

    /// `skip_back` / `skip_forward`: the kind's seconds.
    pub(super) fn skip_by(&mut self, forward: bool) -> Result<(), &'static str> {
        let (back, fwd) = self.rules().skip;
        let p = self.position_now();
        let to = if forward { p + fwd } else { p - back };
        let to = if self.duration > 0.0 {
            to.min(self.duration - 0.5)
        } else {
            to
        };
        self.seek(to.max(0.0))
    }

    /// `chapter`: `value` +1 next, -1 previous (the start of this one when
    /// some seconds in), or `index`.
    pub(super) fn chapter(&mut self, a: &MusicActionReq) -> Result<(), &'static str> {
        let Some((_, o)) = &self.spoken.opened else {
            return Err("bad_request");
        };
        let ch = &o.chapters;
        if ch.is_empty() {
            return Err("bad_request");
        }
        let p = self.position_now();
        let cur = ch.iter().rposition(|c| p >= c.start).unwrap_or(0);
        let to = match (a.index, a.value) {
            (Some(i), _) if i < ch.len() => i,
            (None, Some(v)) if v > 0.0 => (cur + 1).min(ch.len() - 1),
            (None, Some(v)) if v < 0.0 => {
                if p - ch[cur].start > CHAPTER_RESTARTS_S {
                    cur
                } else {
                    cur.saturating_sub(1)
                }
            }
            _ => return Err("bad_request"),
        };
        let start = ch[to].start;
        self.seek(start)
    }
}
