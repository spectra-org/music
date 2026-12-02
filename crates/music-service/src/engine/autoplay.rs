//! Autoplay: when fewer than `AHEAD` entries remain after the current
//! one, the player asks the library side for suggestions like the last
//! few queued (`want_auto`) and queues them marked `auto`. Played tracks
//! (the last `history`), tracks skipped twice and suggestions removed by
//! hand are never suggested; nothing is asked while repeat is on.

use std::collections::VecDeque;

use super::*;

/// Fewer entries than this after the current one: ask for more.
const AHEAD: usize = 2;
/// Suggestions asked for at a time.
const BATCH: usize = 5;
/// Queue entries the suggestions are like (the last ones).
const SEEDS: usize = 5;
/// Skipped this often: not suggested again.
const SKIPS: u8 = 2;

/// What autoplay remembers (and `player.json` keeps).
#[derive(Default)]
pub(super) struct Auto {
    pub(super) on: bool,
    /// The config's `enable` last followed: a changed one overrides the toggle.
    pub(super) cfg: Option<bool>,
    pub(super) history: usize,
    /// Played track ids, oldest first.
    pub(super) played: VecDeque<String>,
    pub(super) skips: HashMap<String, u8>,
    /// Suggestions removed from the queue (this run).
    pub(super) rejected: HashSet<String>,
    /// The queue rev of the last ask (asked again only after a change).
    pub(super) asked: Option<u64>,
    pub(super) pending: bool,
    /// Playback ran out while autoplay was on: the next suggestion plays.
    pub(super) ran_out: bool,
}

impl Engine {
    pub(super) fn set_autoplay(&mut self, on: bool) {
        if self.auto.on == on {
            return;
        }
        self.auto.on = on;
        self.auto.asked = None;
        if !on {
            self.drop_auto();
        }
        self.save();
    }

    /// The config's part (at every connect).
    pub(super) fn autoplay_config(&mut self, enable: bool, history: u32) {
        self.auto.history = history as usize;
        while self.auto.played.len() > self.auto.history {
            self.auto.played.pop_front();
        }
        if self.auto.cfg != Some(enable) {
            self.auto.cfg = Some(enable);
            self.set_autoplay(enable);
            self.save();
        }
    }

    /// Removes the queued suggestions (off, repeat, shuffle).
    pub(super) fn drop_auto(&mut self) {
        if self.queue.remove_auto() > 0 {
            self.after_queue_change();
        }
    }

    /// A track started: it counts as played, and a suggestion is a plain
    /// entry now.
    pub(super) fn auto_started(&mut self) {
        self.queue.accept_current();
        self.auto.ran_out = false;
        let Some(id) = self.queue.current().map(|e| e.track.item.id.clone()) else {
            return;
        };
        self.auto.played.retain(|p| *p != id);
        self.auto.played.push_back(id);
        while self.auto.played.len() > self.auto.history {
            self.auto.played.pop_front();
        }
    }

    /// The user skipped the current track before it counted as played.
    pub(super) fn auto_skipped(&mut self) {
        let early = self.scrobble.as_ref().is_some_and(|s| !s.done);
        if let (true, Some(e)) = (early, self.queue.current()) {
            *self.auto.skips.entry(e.track.item.id.clone()).or_default() += 1;
        }
    }

    pub(super) fn auto_removed(&mut self, i: usize) {
        if let Some(e) = self.queue.get(i).filter(|e| e.track.item.auto) {
            self.auto.rejected.insert(e.track.item.id.clone());
        }
    }

    fn excluded(&self) -> HashSet<String> {
        let a = &self.auto;
        let mut x: HashSet<String> = a.played.iter().cloned().collect();
        x.extend(a.rejected.iter().cloned());
        x.extend(
            a.skips
                .iter()
                .filter(|(_, n)| **n >= SKIPS)
                .map(|(id, _)| id.clone()),
        );
        x.extend(self.queue.entries().iter().map(|e| e.track.item.id.clone()));
        x
    }

    /// Asks for suggestions when the queue runs low (once per queue change).
    pub(super) fn want_auto(&mut self) {
        let a = &self.auto;
        if !a.on
            || !self.rules().autoplay
            || a.pending
            || self.daemon.is_none()
            || self.queue.repeat != Repeat::Off
            || self.queue.is_empty()
            || self.queue.ahead() >= AHEAD
            || a.asked == Some(self.queue.rev())
        {
            return;
        }
        let entries = self.queue.entries();
        let seeds: Vec<WireTrack> = entries
            .iter()
            .rev()
            .take(SEEDS)
            .map(|e| WireTrack::of(&e.track))
            .collect();
        let after = entries.last().map(|e| e.track.item.artist.clone());
        self.auto.asked = Some(self.queue.rev());
        self.auto.pending = true;
        self.to_daemon(FromPlayer::WantAuto {
            seeds,
            exclude: self.excluded().into_iter().collect(),
            after,
            count: BATCH,
        });
    }

    pub(super) fn on_auto(&mut self, tracks: Vec<WireTrack>) {
        self.auto.pending = false;
        if !self.auto.on || self.queue.repeat != Repeat::Off || self.queue.is_empty() {
            return;
        }
        let x = self.excluded();
        let tracks: Vec<Track> = tracks
            .into_iter()
            .map(WireTrack::into_track)
            .filter(|t| !x.contains(&t.item.id))
            .collect();
        if tracks.is_empty() {
            return;
        }
        let at_end = self.queue.ahead() == 0;
        self.queue.add_auto(tracks);
        if at_end && self.auto.ran_out && !self.loaded {
            // It ran out before they came: carry on.
            let next = self.queue.index() + 1;
            self.queue.set_index(next);
            let _ = self.load_current(true, 0.0);
        } else {
            self.after_queue_change();
        }
    }
}
