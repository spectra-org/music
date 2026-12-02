//! Autoplay and instant mixes: where suggestions come from.
//!
//! `SimilarSource` is the port (swappable like the provider parts and
//! `Player`); `subsonic` is its adapter over the server's Subsonic
//! endpoints (`getSimilarSongs`, `getSimilarSongs2`, `getTopSongs`), which
//! Navidrome answers from its agents or an AudioMuse-AI plugin. `suggest`
//! adds the store's fallbacks (the seeds' genres, their decade, then any
//! track) so autoplay never dead-ends, and `pick` keeps what is left fresh
//! (no recent or twice-skipped tracks, no artist twice in a row).
//!
//! Later: an `audiomuse` adapter on AudioMuse-AI's own API
//! (sonic similarity, song paths) beside `subsonic`, chosen by
//! `[music.autoplay] source`; the config rejects it until it is built.

use spectra_music_core::model::MusicTrack;
use spectra_rt::BoxFuture;

use crate::source::{MusicLibrary, Res, Similar, Track};

mod mix;
mod pick;
mod subsonic;
mod suggest;

pub use mix::{MIX_SIZE, MixSeed, mix};
pub use pick::{Rng, pick};
pub use subsonic::SubsonicSimilar;
pub use suggest::{Ask, suggest};

/// What the store's fallbacks and a mix read: the music part and the
/// similar part of the providers (the fleet of every account).
pub trait Catalog: MusicLibrary + Similar {}

impl<T: MusicLibrary + Similar> Catalog for T {}

/// What suggestions are like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seed {
    Track(MusicTrack),
    Album {
        id: String,
        artist_id: Option<String>,
        artist: String,
    },
    Artist {
        id: String,
        name: String,
    },
}

impl Seed {
    pub fn artist_id(&self) -> Option<&str> {
        match self {
            Seed::Track(t) => t.artist_id.as_deref(),
            Seed::Album { artist_id, .. } => artist_id.as_deref(),
            Seed::Artist { id, .. } => Some(id),
        }
    }

    pub fn album_id(&self) -> Option<&str> {
        match self {
            Seed::Track(t) => t.album_id.as_deref(),
            Seed::Album { id, .. } => Some(id),
            Seed::Artist { .. } => None,
        }
    }
}

/// Where suggestions come from.
pub trait SimilarSource: Send + Sync {
    /// Up to `count` tracks like `seed`, best first; none known: empty.
    fn similar<'a>(&'a self, seed: &'a Seed, count: u32) -> BoxFuture<'a, Res<Vec<Track>>>;
}

#[cfg(test)]
mod tests;
