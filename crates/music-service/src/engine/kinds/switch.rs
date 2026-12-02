//! One kind in the queue at a time: starting a book or an
//! episode while music is queued keeps the music queue (tracks, where it
//! was, shuffle) aside; when the other kind's queue ends, the music queue
//! comes back, paused where it was. Kept in `player.json` (`stash`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use spectra_music_core::model::MediaKind;

use crate::link::WireTrack;
use crate::queue::Queue;
use crate::source::Track;

/// A queue kept aside.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stashed {
    pub queue: Vec<WireTrack>,
    pub index: usize,
    pub position: f64,
    pub shuffle: bool,
}

/// Queues kept aside, by kind (`music`, `podcast`, `audiobook`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Stash(pub BTreeMap<String, Stashed>);

/// The kind of what is to play: one kind, else `None` (a mixed list).
pub fn kind_of(tracks: &[Track]) -> Option<MediaKind> {
    let k = tracks.first()?.item.media;
    tracks.iter().all(|t| t.item.media == k).then_some(k)
}

/// What the queue holds (music when empty).
pub fn queue_kind(q: &Queue) -> MediaKind {
    q.entries()
        .first()
        .map_or(MediaKind::Music, |e| e.track.item.media)
}

impl Stash {
    /// `next` is about to replace the queue: a queue of another kind is
    /// kept (`position`: where its current entry was). True when kept.
    pub fn before(&mut self, q: &Queue, position: f64, next: MediaKind) -> bool {
        // A new queue of `next` supersedes one of it kept earlier.
        self.0.remove(next.as_str());
        let now = queue_kind(q);
        if q.is_empty() || now == next {
            return false;
        }
        let s = Stashed {
            queue: q
                .entries()
                .iter()
                .map(|e| WireTrack::of(&e.track))
                .collect(),
            index: q.index(),
            position,
            shuffle: q.shuffle(),
        };
        self.0.insert(now.as_str().to_string(), s);
        true
    }

    /// A queue of `ended` ran out: the music queue kept aside, if any
    /// (only another kind's end brings it back).
    pub fn take_back(&mut self, ended: MediaKind) -> Option<Stashed> {
        if ended == MediaKind::Music {
            return None;
        }
        self.0.remove(MediaKind::Music.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
