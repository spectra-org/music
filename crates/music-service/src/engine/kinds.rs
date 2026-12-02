//! Kind-aware playback rules. One engine plays every media kind;
//! what differs is here: music plays gapless, scrobbles and autoplays;
//! podcasts and audiobooks resume where they were, play at a speed, skip
//! by seconds, have chapters and a sleep timer, and report progress to
//! their provider.
//!
//! The queue holds one kind at a time (`switch`): starting another kind
//! keeps the queue that was there and brings it back when the other ends.

use spectra_music_core::model::MediaKind;

pub mod progress;
pub mod rewind;
pub mod sleep;
pub mod switch;

/// Skips and speeds for spoken kinds (0.5-3x, pitch-corrected by mpv).
pub const MIN_SPEED: f64 = 0.5;
pub const MAX_SPEED: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub gapless: bool,
    pub scrobble: bool,
    pub autoplay: bool,
    /// Start where the listener left off (the provider's progress).
    pub resume: bool,
    pub speed: bool,
    pub chapters: bool,
    pub sleep: bool,
    /// Progress reported to the provider this often while playing (and on
    /// pause and stop); `None`: never.
    pub progress_every_ms: Option<u64>,
    /// Skip back and forward, seconds.
    pub skip: (f64, f64),
}

impl Rules {
    pub fn of(kind: MediaKind) -> Self {
        match kind {
            MediaKind::Music => Self {
                gapless: true,
                scrobble: true,
                autoplay: true,
                resume: false,
                speed: false,
                chapters: false,
                sleep: false,
                progress_every_ms: None,
                skip: (5.0, 5.0),
            },
            MediaKind::Podcast => Self {
                skip: (15.0, 30.0),
                ..Self::spoken()
            },
            MediaKind::Audiobook => Self {
                skip: (30.0, 30.0),
                ..Self::spoken()
            },
        }
    }

    fn spoken() -> Self {
        Self {
            gapless: false,
            scrobble: false,
            autoplay: false,
            resume: true,
            speed: true,
            chapters: true,
            sleep: true,
            progress_every_ms: Some(10_000),
            skip: (15.0, 30.0),
        }
    }
}

/// A playback speed within 0.5-3x (1 for kinds without speed).
pub fn speed_for(kind: MediaKind, wanted: f64) -> f64 {
    if !Rules::of(kind).speed || !wanted.is_finite() {
        return 1.0;
    }
    wanted.clamp(MIN_SPEED, MAX_SPEED)
}

#[cfg(test)]
mod tests;
