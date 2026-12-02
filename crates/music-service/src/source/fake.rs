//! A small fake server for the port's wrappers: a few albums,
//! artists and tracks with server ids, stars and streams recorded.

use std::sync::Mutex;

use spectra_music_core::model::{MediaKind, MusicAlbum, MusicArtist, MusicGenre, MusicTrack};

use super::*;

pub struct Shelf {
    pub id: Identity,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub tracks: Vec<Track>,
    pub genres: Vec<MusicGenre>,
    pub offline: bool,
    pub stars: Mutex<Vec<String>>,
    pub asked: Mutex<Vec<String>>,
    pub proxy: Option<String>,
    /// Lists every track in pages (`library_tracks`); else `Unsupported`.
    pub bulk: bool,
}

pub fn track(id: &str, album: &str, artist: &str) -> Track {
    Covered::new(
        MusicTrack {
            id: id.into(),
            title: format!("T {id}"),
            album_id: Some(album.into()),
            artist_id: Some(artist.into()),
            artist: artist.into(),
            ..Default::default()
        },
        Some(format!("al-{album}")),
    )
}

pub fn album(id: &str, name: &str) -> Album {
    Covered::new(
        MusicAlbum {
            id: id.into(),
            name: name.into(),
            artist_id: Some("ar1".into()),
            songs: 1,
            ..Default::default()
        },
        Some(format!("al-{id}")),
    )
}

pub fn artist(id: &str, name: &str) -> Artist {
    Covered::new(
        MusicArtist {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        },
        None,
    )
}

impl Shelf {
    /// A server with `albums` (id, name), one artist and a track per album.
    pub fn with(albums: &[(&str, &str)], artist_name: &str) -> Self {
        Self {
            id: Identity {
                account: String::new(),
                kind: ProviderKind::Subsonic,
            },
            albums: albums.iter().map(|(i, n)| album(i, n)).collect(),
            artists: vec![artist("ar1", artist_name)],
            tracks: albums
                .iter()
                .map(|(i, _)| track(&format!("t-{i}"), i, "ar1"))
                .collect(),
            genres: vec![MusicGenre {
                id: "Rock".into(),
                name: "Rock".into(),
                albums: albums.len() as u32,
                songs: albums.len() as u32,
            }],
            offline: false,
            stars: Mutex::new(Vec::new()),
            asked: Mutex::new(Vec::new()),
            proxy: None,
            bulk: true,
        }
    }

    fn up(&self) -> Res<()> {
        if self.offline {
            Err(SourceError::Network)
        } else {
            Ok(())
        }
    }

    fn ask(&self, what: &str) {
        self.asked.lock().unwrap().push(what.to_string());
    }
}

impl Provider for Shelf {
    fn identity(&self) -> &Identity {
        &self.id
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::new(&[MediaKind::Music], &[Feature::Star, Feature::Search])
    }
    fn ping(&self) -> BoxFuture<'_, Res<ServerInfo>> {
        Box::pin(async move {
            self.up()?;
            Ok(ServerInfo {
                version: None,
                open_subsonic: true,
            })
        })
    }
    fn music(&self) -> Option<&dyn MusicLibrary> {
        Some(self)
    }
    fn stars(&self) -> Option<&dyn Stars> {
        Some(self)
    }
    fn streams(&self) -> Option<&dyn Streams> {
        Some(self)
    }
}

impl MusicLibrary for Shelf {
    fn albums(&self, _: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Album>>> {
        Box::pin(async move {
            self.up()?;
            Ok(self
                .albums
                .iter()
                .skip(offset as usize)
                .take(size as usize)
                .cloned()
                .collect())
        })
    }
    fn artists(&self) -> BoxFuture<'_, Res<Vec<Artist>>> {
        Box::pin(async move {
            self.up()?;
            Ok(self.artists.clone())
        })
    }
    fn artist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Artist, Vec<Album>)>> {
        Box::pin(async move {
            self.ask(&format!("artist {id}"));
            let a = self
                .artists
                .iter()
                .find(|a| a.item.id == id)
                .ok_or(SourceError::NotFound)?;
            Ok((a.clone(), self.albums.clone()))
        })
    }
    fn album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<Track>)>> {
        Box::pin(async move {
            self.ask(&format!("album {id}"));
            self.up()?;
            let a = self
                .albums
                .iter()
                .find(|a| a.item.id == id)
                .ok_or(SourceError::NotFound)?;
            let t = self
                .tracks
                .iter()
                .filter(|t| t.item.album_id.as_deref() == Some(id))
                .cloned()
                .collect();
            Ok((a.clone(), t))
        })
    }
    fn playlists(&self) -> BoxFuture<'_, Res<Vec<Playlist>>> {
        Box::pin(async move { Ok(Vec::new()) })
    }
    fn playlist<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Res<(Playlist, Vec<Track>)>> {
        Box::pin(async move { Err(SourceError::NotFound) })
    }
    fn track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Track>> {
        Box::pin(async move {
            self.ask(&format!("track {id}"));
            self.tracks
                .iter()
                .find(|t| t.item.id == id)
                .cloned()
                .ok_or(SourceError::NotFound)
        })
    }
    fn search<'a>(&'a self, _: &'a str, _: u32) -> BoxFuture<'a, Res<SearchResult>> {
        Box::pin(async move {
            self.up()?;
            Ok(SearchResult {
                artists: self.artists.clone(),
                albums: self.albums.clone(),
                tracks: self.tracks.clone(),
            })
        })
    }
    fn genres(&self) -> BoxFuture<'_, Res<Vec<MusicGenre>>> {
        Box::pin(async move { Ok(self.genres.clone()) })
    }
    fn library_tracks(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<SyncTrack>>> {
        Box::pin(async move {
            self.ask(&format!("tracks {offset}"));
            self.up()?;
            if !self.bulk {
                return Err(SourceError::Unsupported);
            }
            Ok(self
                .tracks
                .iter()
                .skip(offset as usize)
                .take(size as usize)
                .cloned()
                .map(SyncTrack::plain)
                .collect())
        })
    }
    fn starred_tracks(&self) -> BoxFuture<'_, Res<Option<Vec<String>>>> {
        Box::pin(async move { Ok(Some(vec![self.tracks[0].item.id.clone()])) })
    }
}

impl Stars for Shelf {
    fn star<'a>(&'a self, id: &'a str, _: StarKind, _: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            self.stars.lock().unwrap().push(id.to_string());
            Ok(())
        })
    }
}

impl Streams for Shelf {
    fn stream_url(&self, id: &str) -> String {
        format!("https://{}/stream?id={id}", self.artists[0].item.name)
    }
    fn stream_headers(&self) -> Vec<String> {
        self.proxy
            .iter()
            .map(|p| format!("Authorization: {p}"))
            .collect()
    }
}
