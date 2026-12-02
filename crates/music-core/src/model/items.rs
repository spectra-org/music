//! Library items: server info, tracks, albums, artists, playlists,
//! genres, the `MusicItem` / `MusicEntry` wrappers, and lyrics.

use serde::{Deserialize, Serialize};

use super::{
    Audiobook, BookAuthor, BookCollection, BookSeries, MediaKind, MusicDisc, PodcastEpisode,
    PodcastShow,
};

/// The server behind the account (from `ping`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicServerInfo {
    /// The account name from the config.
    pub name: String,
    /// The server software's version, when it says (OpenSubsonic).
    pub version: Option<String>,
    pub open_subsonic: bool,
}

/// A song. `cover`: an absolute path of a cached file, or `None` while it is
/// fetched (a `music_cover` follows) or when there is none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "track")]
pub struct MusicTrack {
    pub id: String,
    /// The account it comes from (also the prefix of `id`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// `music` (default, not sent), `podcast` or `audiobook`: the
    /// playable unit of every kind is a track.
    #[serde(default, skip_serializing_if = "MediaKind::is_music")]
    pub media: MediaKind,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub album: String,
    pub album_id: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u32>,
    /// Seconds.
    pub duration: u32,
    pub cover: Option<String>,
    pub starred: bool,
    /// A queued autoplay suggestion, not started yet; only in queue
    /// replies (absent when false).
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "album")]
pub struct MusicAlbum {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    pub name: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub year: Option<u32>,
    pub songs: u32,
    /// Seconds.
    pub duration: u32,
    pub cover: Option<String>,
    pub starred: bool,
    pub play_count: Option<u64>,
    /// The release type: `album`, `ep`, `single`, `compilation`,
    /// `live`; in an artist reply also `appears_on`. Absent from older
    /// daemons.
    #[serde(default)]
    pub release: String,
    /// Disc subtitles (OpenSubsonic `discTitles`), only for discs that
    /// have one; absent when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discs: Vec<MusicDisc>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "artist")]
pub struct MusicArtist {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    pub name: String,
    pub albums: u32,
    pub cover: Option<String>,
    pub starred: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "playlist")]
pub struct MusicPlaylist {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    pub name: String,
    pub songs: u32,
    /// Seconds.
    pub duration: u32,
    pub cover: Option<String>,
    pub owner: Option<String>,
}

/// A genre: `id` is its name (Subsonic has no genre ids).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "genre")]
pub struct MusicGenre {
    pub id: String,
    pub name: String,
    pub albums: u32,
    pub songs: u32,
}

/// One item of a reply; its `kind` says which.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MusicItem {
    Album(MusicAlbum),
    Artist(MusicArtist),
    Playlist(MusicPlaylist),
    Track(MusicTrack),
    Genre(MusicGenre),
    // Podcasts and audiobooks.
    Show(PodcastShow),
    Episode(PodcastEpisode),
    Book(Audiobook),
    // What books are grouped by.
    Author(BookAuthor),
    Series(BookSeries),
    Collection(BookCollection),
}

impl MusicItem {
    pub fn id(&self) -> &str {
        match self {
            Self::Album(a) => &a.id,
            Self::Artist(a) => &a.id,
            Self::Playlist(p) => &p.id,
            Self::Track(t) => &t.id,
            Self::Genre(g) => &g.id,
            Self::Show(s) => &s.id,
            Self::Episode(e) => &e.id,
            Self::Book(b) => &b.id,
            Self::Author(a) => &a.id,
            Self::Series(s) => &s.id,
            Self::Collection(c) => &c.id,
        }
    }

    /// The cover slot; `None` for items without covers (genres).
    pub fn cover_mut(&mut self) -> Option<&mut Option<String>> {
        match self {
            Self::Album(a) => Some(&mut a.cover),
            Self::Artist(a) => Some(&mut a.cover),
            Self::Playlist(p) => Some(&mut p.cover),
            Self::Track(t) => Some(&mut t.cover),
            Self::Show(s) => Some(&mut s.cover),
            Self::Episode(e) => Some(&mut e.cover),
            Self::Book(b) => Some(&mut b.cover),
            Self::Author(a) => Some(&mut a.cover),
            Self::Series(s) => Some(&mut s.cover),
            Self::Collection(c) => Some(&mut c.cover),
            Self::Genre(_) => None,
        }
    }
}

/// An entry of `music_result.items`: an item, or for `home` a shelf.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
// Entries are moved into a reply once; boxing the item would only add noise.
#[allow(clippy::large_enum_variant)]
pub enum MusicEntry {
    Item(MusicItem),
    Shelf {
        shelf: String,
        items: Vec<MusicItem>,
    },
}

/// One lyric line: `start` ms into the track, `None` when not synced.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicLyricLine {
    pub start: Option<u64>,
    pub text: String,
}

/// A track's lyrics. `source`: `server` (OpenSubsonic
/// `getLyricsBySongId`), `server_plain` (Subsonic `getLyrics`) or `lrclib`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicLyrics {
    pub synced: bool,
    pub source: String,
    pub lines: Vec<MusicLyricLine>,
    pub lang: Option<String>,
}
