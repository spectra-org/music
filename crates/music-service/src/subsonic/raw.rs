//! The server's JSON shapes (songs, albums, artists, playlists, lists)
//! and how they become the source's items.

use serde::Deserialize;
use serde_json::Value;
use spectra_music_core::model::{
    MusicAlbum, MusicArtist, MusicDisc, MusicPlaylist, MusicTrack, sort_by_disc,
};

use crate::library::iso_ms;
use crate::source::{Album, AlbumSort, Artist, Covered, Playlist, SyncAlbum, Track};

pub(super) fn starred(v: &Option<Value>) -> bool {
    !matches!(v, None | Some(Value::Null) | Some(Value::Bool(false)))
}

/// The item's cover id, else `fallback`: Navidrome leaves `coverArt` out in
/// places (artists always, some albums) yet serves `getCoverArt` for an
/// album, artist or playlist id.
pub(super) fn cover_or(cover_art: Option<String>, fallback: Option<&str>) -> Option<String> {
    cover_art
        .filter(|c| !c.is_empty())
        .or_else(|| fallback.filter(|f| !f.is_empty()).map(str::to_string))
}

pub(super) fn nonzero(v: Option<u32>) -> Option<u32> {
    v.filter(|x| *x > 0)
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RawSong {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) artist_id: Option<String>,
    pub(super) album: String,
    pub(super) album_id: Option<String>,
    pub(super) track: Option<u32>,
    pub(super) disc_number: Option<u32>,
    pub(super) year: Option<u32>,
    pub(super) duration: Option<u32>,
    pub(super) cover_art: Option<String>,
    pub(super) starred: Option<Value>,
    pub(super) created: Option<String>,
    pub(super) played: Option<String>,
    pub(super) play_count: Option<u64>,
}

impl RawSong {
    pub(super) fn into_track(self) -> Track {
        let cover = cover_or(self.cover_art, self.album_id.as_deref());
        Covered::new(
            MusicTrack {
                account: String::new(),
                media: Default::default(),
                id: self.id,
                title: self.title,
                artist: self.artist,
                artist_id: self.artist_id,
                album: self.album,
                album_id: self.album_id,
                track: nonzero(self.track),
                disc: nonzero(self.disc_number),
                year: nonzero(self.year),
                duration: self.duration.unwrap_or(0),
                cover: None,
                starred: starred(&self.starred),
                auto: false,
            },
            cover,
        )
    }
}

/// An OpenSubsonic ItemDate; only the year is used.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct RawDate {
    pub(super) year: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct RawDiscTitle {
    pub(super) disc: u32,
    pub(super) title: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RawAlbum {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) artist: String,
    pub(super) artist_id: Option<String>,
    pub(super) year: Option<u32>,
    /// OpenSubsonic: the first release (a remaster's `year` is its own).
    pub(super) original_release_date: Option<RawDate>,
    pub(super) song_count: u32,
    pub(super) duration: u32,
    pub(super) cover_art: Option<String>,
    pub(super) starred: Option<Value>,
    pub(super) play_count: Option<u64>,
    pub(super) created: Option<String>,
    pub(super) played: Option<String>,
    pub(super) changed: Option<String>,
    pub(super) genre: Option<String>,
    pub(super) genres: Vec<super::lists::RawGenreRef>,
    /// OpenSubsonic.
    pub(super) release_types: Vec<String>,
    pub(super) is_compilation: bool,
    /// OpenSubsonic: disc subtitles.
    pub(super) disc_titles: Vec<RawDiscTitle>,
    pub(super) song: Vec<RawSong>,
}

impl RawAlbum {
    pub(super) fn split(mut self) -> (Album, Vec<Track>) {
        let songs = std::mem::take(&mut self.song);
        let album = self.into_album();
        // One cover file per album: the tracks show the album's.
        let mut tracks = songs
            .into_iter()
            .map(|s| {
                let mut t = s.into_track();
                if album.cover.is_some() {
                    t.cover = album.cover.clone();
                }
                t
            })
            .collect::<Vec<_>>();
        sort_by_disc(&mut tracks, |t| &t.item);
        (album, tracks)
    }

    pub(super) fn into_sync(mut self) -> SyncAlbum {
        let created = self.created.take().as_deref().and_then(iso_ms);
        let played = self.played.take().as_deref().and_then(iso_ms);
        let starred_at = match &self.starred {
            Some(Value::String(s)) => iso_ms(s),
            _ => None,
        };
        let changed = self.changed.take();
        let genres = self.take_genres();
        SyncAlbum {
            album: self.into_album(),
            created,
            played,
            starred_at,
            changed,
            genres,
        }
    }

    pub(super) fn into_album(self) -> Album {
        let cover = cover_or(self.cover_art, Some(&self.id));
        let release = crate::library::release::classify(
            &self.release_types,
            self.is_compilation,
            self.song_count,
        )
        .to_string();
        Covered::new(
            MusicAlbum {
                account: String::new(),
                id: self.id,
                name: self.name,
                artist: self.artist,
                artist_id: self.artist_id,
                year: nonzero(self.original_release_date.and_then(|d| d.year))
                    .or(nonzero(self.year)),
                songs: self.song_count,
                duration: self.duration,
                cover: None,
                starred: starred(&self.starred),
                play_count: self.play_count,
                release,
                discs: self
                    .disc_titles
                    .into_iter()
                    .filter(|d| !d.title.trim().is_empty())
                    .map(|d| MusicDisc {
                        disc: d.disc,
                        title: d.title,
                    })
                    .collect(),
            },
            cover,
        )
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RawArtist {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) album_count: u32,
    pub(super) cover_art: Option<String>,
    pub(super) starred: Option<Value>,
    pub(super) album: Vec<RawAlbum>,
}

impl RawArtist {
    pub(super) fn split(mut self) -> (Artist, Vec<Album>) {
        let albums = std::mem::take(&mut self.album);
        (
            self.into_artist(),
            albums.into_iter().map(RawAlbum::into_album).collect(),
        )
    }

    pub(super) fn into_artist(self) -> Artist {
        let cover = cover_or(self.cover_art, Some(&self.id));
        Covered::new(
            MusicArtist {
                account: String::new(),
                id: self.id,
                name: self.name,
                albums: self.album_count,
                cover: None,
                starred: starred(&self.starred),
            },
            cover,
        )
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RawPlaylist {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) song_count: u32,
    pub(super) duration: u32,
    pub(super) owner: Option<String>,
    pub(super) cover_art: Option<String>,
    pub(super) changed: Option<String>,
    pub(super) entry: Vec<RawSong>,
}

impl RawPlaylist {
    pub(super) fn split(mut self) -> (Playlist, Vec<Track>) {
        let songs = std::mem::take(&mut self.entry);
        (
            self.into_playlist(),
            songs.into_iter().map(RawSong::into_track).collect(),
        )
    }

    pub(super) fn into_playlist(self) -> Playlist {
        let cover = cover_or(self.cover_art, Some(&self.id));
        Covered::new(
            MusicPlaylist {
                account: String::new(),
                id: self.id,
                name: self.name,
                songs: self.song_count,
                duration: self.duration,
                cover: None,
                owner: self.owner,
            },
            cover,
        )
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct AlbumList {
    pub(super) album: Vec<RawAlbum>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Index {
    pub(super) artist: Vec<RawArtist>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Indexes {
    pub(super) index: Vec<Index>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Playlists {
    pub(super) playlist: Vec<RawPlaylist>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Search3 {
    pub(super) artist: Vec<RawArtist>,
    pub(super) album: Vec<RawAlbum>,
    pub(super) song: Vec<RawSong>,
}

pub(super) fn sort_type(s: AlbumSort) -> &'static str {
    match s {
        AlbumSort::Newest => "newest",
        AlbumSort::Recent => "recent",
        AlbumSort::Frequent => "frequent",
        AlbumSort::Random => "random",
        AlbumSort::Alpha => "alphabeticalByName",
        AlbumSort::Starred => "starred",
    }
}
