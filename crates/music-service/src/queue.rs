//! The play queue: owned by the daemon, fed to the player one track
//! (and the one after it, for gapless) at a time.
//!
//! Shuffle reorders the queue itself (the current track first, the rest at
//! random) and keeps the order from before, so turning it off restores it
//! with the changes made meanwhile (added, removed; a moved entry keeps its
//! old place there).

use crate::source::Track;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "off" => Self::Off,
            "all" => Self::All,
            "one" => Self::One,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Unique in this queue (a track may be queued twice).
    pub uid: u64,
    pub track: Track,
}

pub struct Queue {
    entries: Vec<Entry>,
    index: usize,
    shuffle: bool,
    /// The order before shuffling, by uid.
    unshuffled: Vec<u64>,
    pub repeat: Repeat,
    next_uid: u64,
    rev: u64,
    rng: u64,
}

impl Queue {
    pub fn new(seed: u64) -> Self {
        Self {
            entries: Vec::new(),
            index: 0,
            shuffle: false,
            unshuffled: Vec::new(),
            repeat: Repeat::Off,
            next_uid: 1,
            rev: 0,
            rng: seed | 1,
        }
    }

    /// A seed from the system's random source.
    pub fn seeded() -> Self {
        let mut b = [0u8; 8];
        let _ = getrandom::fill(&mut b);
        Self::new(u64::from_le_bytes(b))
    }

    fn rand(&mut self, n: usize) -> usize {
        // xorshift64
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % n as u64) as usize
    }

    /// Shuffles everything after `keep`.
    fn shuffle_from(&mut self, keep: usize) {
        let first = keep + 1;
        for i in (first + 1..self.entries.len()).rev() {
            let j = first + self.rand(i - first + 1);
            self.entries.swap(i, j);
        }
    }

    fn entries_of(&mut self, tracks: Vec<Track>) -> Vec<Entry> {
        tracks
            .into_iter()
            .map(|track| {
                let uid = self.next_uid;
                self.next_uid += 1;
                Entry { uid, track }
            })
            .collect()
    }

    fn changed(&mut self) {
        self.rev += 1;
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn get(&self, i: usize) -> Option<&Entry> {
        self.entries.get(i)
    }

    pub fn current(&self) -> Option<&Entry> {
        self.entries.get(self.index)
    }

    pub fn tracks_mut(&mut self) -> impl Iterator<Item = &mut Track> {
        self.entries.iter_mut().map(|e| &mut e.track)
    }

    pub fn position_of(&self, uid: u64) -> Option<usize> {
        self.entries.iter().position(|e| e.uid == uid)
    }

    /// A new queue starting at `start`. `shuffle`: `Some` sets it, `None`
    /// keeps the current setting; shuffled, `start` plays first.
    pub fn replace(&mut self, tracks: Vec<Track>, start: usize, shuffle: Option<bool>) {
        self.entries = self.entries_of(tracks);
        self.unshuffled = self.entries.iter().map(|e| e.uid).collect();
        self.shuffle = shuffle.unwrap_or(self.shuffle);
        self.index = start.min(self.entries.len().saturating_sub(1));
        if self.shuffle && !self.entries.is_empty() {
            let cur = self.entries.remove(self.index);
            self.entries.insert(0, cur);
            self.index = 0;
            self.shuffle_from(0);
        }
        self.changed();
    }

    /// A saved queue back, in its play order; with shuffle on,
    /// turning it off keeps that order.
    pub fn restore(&mut self, tracks: Vec<Track>, index: usize, shuffle: bool) {
        self.entries = self.entries_of(tracks);
        self.unshuffled = self.entries.iter().map(|e| e.uid).collect();
        self.shuffle = shuffle;
        self.index = index.min(self.entries.len().saturating_sub(1));
        self.changed();
    }

    pub fn set_index(&mut self, i: usize) -> bool {
        if i >= self.entries.len() {
            return false;
        }
        if i != self.index {
            self.index = i;
            self.changed();
        }
        true
    }

    /// What plays after the current one. `auto`: the current one ended
    /// (repeat one plays it again); else the user skipped.
    pub fn next_index(&self, auto: bool) -> Option<usize> {
        let n = self.entries.len();
        if n == 0 {
            return None;
        }
        if auto && self.repeat == Repeat::One {
            return Some(self.index);
        }
        if self.index + 1 < n {
            Some(self.index + 1)
        } else if self.repeat != Repeat::Off {
            Some(0)
        } else {
            None
        }
    }

    /// The one before; `None`: restart the current one.
    pub fn prev_index(&self) -> Option<usize> {
        if self.index > 0 {
            Some(self.index - 1)
        } else if self.repeat == Repeat::All && self.entries.len() > 1 {
            Some(self.entries.len() - 1)
        } else {
            None
        }
    }
}

mod auto;
mod edit;
#[cfg(test)]
mod tests;
