//! The music part of a provider: the catalog
//! (albums, artists, playlists, genres, songs, search) and what a library
//! sync reads.

use super::{BoxFuture, Res};
use crate::model::{MusicAlbum, MusicArtist, MusicGenre, MusicPlaylist, MusicTrack};

/// An item and its cover id on the server (never sent to the shell).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Covered<T> {
    pub item: T,
    pub cover: Option<String>,
}

impl<T> Covered<T> {
    pub fn new(item: T, cover: Option<String>) -> Self {
        Self { item, cover }
    }
}

pub type Track = Covered<MusicTrack>;
pub type Album = Covered<MusicAlbum>;
pub type Artist = Covered<MusicArtist>;
pub type Playlist = Covered<MusicPlaylist>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInfo {
    pub version: Option<String>,
    pub open_subsonic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlbumSort {
    Newest,
    Recent,
    Frequent,
    Random,
    Alpha,
    Starred,
}

impl AlbumSort {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "newest" => Self::Newest,
            "recent" => Self::Recent,
            "frequent" => Self::Frequent,
            "random" => Self::Random,
            "alpha" => Self::Alpha,
            "starred" => Self::Starred,
            _ => return None,
        })
    }
}

/// What `star` applies to (Subsonic takes `id`, `albumId` or `artistId`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarKind {
    Track,
    Album,
    Artist,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchResult {
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub tracks: Vec<Track>,
}

/// An album from the library listing with what the store sorts and
/// compares by: dates as unix ms, `changed` the server's change marker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncAlbum {
    pub album: Album,
    pub created: Option<i64>,
    pub played: Option<i64>,
    pub starred_at: Option<i64>,
    pub changed: Option<String>,
    /// Its genres: Subsonic `genre` and OpenSubsonic `genres`.
    pub genres: Vec<String>,
}

impl SyncAlbum {
    pub fn plain(album: Album) -> Self {
        Self {
            album,
            created: None,
            played: None,
            starred_at: None,
            changed: None,
            genres: Vec::new(),
        }
    }
}

/// A track of an album fetched by a sync: what the Songs sorts use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncTrack {
    pub track: Track,
    pub created: Option<i64>,
    pub played: Option<i64>,
    pub play_count: Option<u64>,
    pub starred_at: Option<i64>,
}

impl SyncTrack {
    pub fn plain(track: Track) -> Self {
        Self {
            track,
            created: None,
            played: None,
            play_count: None,
            starred_at: None,
        }
    }
}

/// A playlist and its change marker (Subsonic `changed`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncPlaylist {
    pub playlist: Playlist,
    pub changed: Option<String>,
}

pub trait MusicLibrary: Send + Sync {
    fn albums(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Album>>>;
    /// Every artist, A-Z.
    fn artists(&self) -> BoxFuture<'_, Res<Vec<Artist>>>;
    fn artist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Artist, Vec<Album>)>>;
    fn album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<Track>)>>;
    fn playlists(&self) -> BoxFuture<'_, Res<Vec<Playlist>>>;
    fn playlist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Playlist, Vec<Track>)>>;
    fn track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Track>>;
    /// Artists, albums and tracks, `count` each.
    fn search<'a>(&'a self, query: &'a str, count: u32) -> BoxFuture<'a, Res<SearchResult>>;
    /// Every album, A-Z by name, a page at a time, with dates.
    fn library_albums(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<SyncAlbum>>> {
        Box::pin(async move {
            Ok(self
                .albums(AlbumSort::Alpha, offset, size)
                .await?
                .into_iter()
                .map(SyncAlbum::plain)
                .collect())
        })
    }
    /// An album and its tracks with their dates and counts (a sync).
    fn library_album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<SyncTrack>)>> {
        Box::pin(async move {
            let (a, t) = self.album(id).await?;
            Ok((a, t.into_iter().map(SyncTrack::plain).collect()))
        })
    }
    /// A page of every track in the library, in a stable order (a sync
    /// that needs many albums' tracks: a few big pages instead of one call
    /// per album). `Unsupported`: albums are fetched one by one.
    fn library_tracks(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<SyncTrack>>> {
        let _ = (offset, size);
        Box::pin(async move { Err(super::SourceError::Unsupported) })
    }
    /// Every genre with its counts; none known: empty.
    fn genres(&self) -> BoxFuture<'_, Res<Vec<MusicGenre>>> {
        Box::pin(async move { Ok(Vec::new()) })
    }
    /// A page of a genre's albums in the server's order (before the
    /// first sync).
    fn genre_albums<'a>(
        &'a self,
        genre: &'a str,
        offset: u32,
        size: u32,
    ) -> BoxFuture<'a, Res<Vec<Album>>> {
        let _ = (genre, offset, size);
        Box::pin(async move { Ok(Vec::new()) })
    }
    /// A page of songs (before the first sync): `Random` and `Starred`
    /// as asked, the others in the server's order.
    fn songs(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Track>>> {
        let _ = (sort, offset, size);
        Box::pin(async move { Ok(Vec::new()) })
    }
    /// Every playlist with its change marker.
    fn library_playlists(&self) -> BoxFuture<'_, Res<Vec<SyncPlaylist>>> {
        Box::pin(async move {
            Ok(self
                .playlists()
                .await?
                .into_iter()
                .map(|playlist| SyncPlaylist {
                    playlist,
                    changed: None,
                })
                .collect())
        })
    }
    /// When the server last scanned its files (Navidrome `lastScan`), if it says.
    fn scan_status(&self) -> BoxFuture<'_, Res<Option<String>>> {
        Box::pin(async move { Ok(None) })
    }
    /// The ids of every starred track (`getStarred2`); `None`: not known.
    fn starred_tracks(&self) -> BoxFuture<'_, Res<Option<Vec<String>>>> {
        Box::pin(async move { Ok(None) })
    }
}
