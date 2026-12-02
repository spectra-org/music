//! The feature parts of a provider, one trait per capability: stars,
//! scrobbles, lyrics, similar songs, covers and streams. Ids are the
//! provider's (scoped by the service around it).

use super::{BoxFuture, Res, StarKind, Track};
use crate::model::{MusicLyrics, MusicTrack};

/// `Feature::Star`.
pub trait Stars: Send + Sync {
    fn star<'a>(&'a self, id: &'a str, kind: StarKind, on: bool) -> BoxFuture<'a, Res<()>>;
}

/// `Feature::Scrobble`.
pub trait Scrobbles: Send + Sync {
    /// `at_ms`: when it started (unix ms); `submission` false = now playing.
    fn scrobble<'a>(&'a self, id: &'a str, at_ms: u64, submission: bool) -> BoxFuture<'a, Res<()>>;
}

/// What a lyrics lookup knows of the track.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LyricsQuery {
    pub id: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    /// Seconds, 0 when unknown.
    pub duration: u32,
}

impl From<&MusicTrack> for LyricsQuery {
    fn from(t: &MusicTrack) -> Self {
        Self {
            id: t.id.clone(),
            artist: t.artist.clone(),
            title: t.title.clone(),
            album: t.album.clone(),
            duration: t.duration,
        }
    }
}

/// `Feature::Lyrics`: the provider's own lyrics.
pub trait LyricsSource: Send + Sync {
    /// Every lyrics entry the server has for the track; none: empty.
    fn lyrics_for<'a>(&'a self, q: &'a LyricsQuery) -> BoxFuture<'a, Res<Vec<MusicLyrics>>>;
}

/// `Feature::Similar`: songs like a track, album or artist.
pub trait Similar: Send + Sync {
    /// Subsonic `getSimilarSongs`; none known: empty.
    fn similar_songs<'a>(&'a self, id: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>>;
    /// Songs by artists like this one (`getSimilarSongs2`).
    fn similar_songs2<'a>(
        &'a self,
        artist_id: &'a str,
        count: u32,
    ) -> BoxFuture<'a, Res<Vec<Track>>>;
    /// The artist's most popular songs (`getTopSongs`, by name).
    fn top_songs<'a>(&'a self, artist: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>>;
}

/// `Feature::Cover`: cover images by cover id.
pub trait Covers: Send + Sync {
    fn cover<'a>(&'a self, cover_id: &'a str, size: u32) -> BoxFuture<'a, Res<Vec<u8>>>;
}

/// Playback: where the player streams an item from.
pub trait Streams: Send + Sync {
    /// The address (carries credentials: never logged).
    fn stream_url(&self, id: &str) -> String;
    /// HTTP headers the player must send (a proxy's `Authorization`).
    fn stream_headers(&self) -> Vec<String>;
    /// Items that need a playback session first (an
    /// Audiobookshelf book or episode): opened before the player loads it;
    /// `None` (the default): `stream_url` as it is.
    fn open<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Res<Option<Opened>>> {
        Box::pin(async { Ok(None) })
    }
}

/// An opened playback session: what the player loads, from where, and the
/// chapters to step through. `url` carries credentials: never logged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opened {
    pub url: String,
    /// Where the provider says the listener is (seconds; 0 when finished).
    pub position: f64,
    pub duration: f64,
    pub chapters: Vec<crate::model::MediaChapter>,
    /// When that position was last reported to the provider, by any
    /// device (unix ms; 0: unknown).
    pub updated: u64,
}
