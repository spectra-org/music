//! `Subsonic` as a provider: its identity and capabilities, and the
//! music part of the port (`MusicLibrary`), each call as API requests. The
//! feature parts are in `parts.rs`.

use serde_json::Value;
use spectra_music_core::model::{MediaKind, MusicGenre};
use spectra_rt::BoxFuture;

use super::Subsonic;
use super::raw::{
    AlbumList, Indexes, Playlists, RawAlbum, RawArtist, RawPlaylist, RawSong, Search3, sort_type,
};
use crate::source::{
    Album, AlbumSort, Artist, Capabilities, Covers, Feature, Identity, LyricsSource, MusicLibrary,
    Playlist, Provider, Res, Scrobbles, SearchResult, ServerInfo, Similar, SourceError, Stars,
    Streams, SyncAlbum, SyncPlaylist, SyncTrack, Track,
};

/// What every Subsonic server offers (OpenSubsonic extras are asked per
/// call: lyrics by id, release types).
pub const FEATURES: [Feature; 9] = [
    Feature::Search,
    Feature::Playlists,
    Feature::Star,
    Feature::Scrobble,
    Feature::Lyrics,
    Feature::Similar,
    Feature::Cover,
    Feature::Genres,
    Feature::ReleaseTypes,
];

impl Provider for Subsonic {
    fn identity(&self) -> &Identity {
        &self.identity
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::new(&[MediaKind::Music], &FEATURES)
    }

    fn ping(&self) -> BoxFuture<'_, Res<ServerInfo>> {
        Box::pin(async move {
            let v = self.call("ping", &[]).await?;
            Ok(ServerInfo {
                version: v
                    .get("serverVersion")
                    .and_then(Value::as_str)
                    .map(|s| s.chars().take(64).collect()),
                open_subsonic: v.get("openSubsonic").and_then(Value::as_bool) == Some(true),
            })
        })
    }

    fn music(&self) -> Option<&dyn MusicLibrary> {
        Some(self)
    }
    fn stars(&self) -> Option<&dyn Stars> {
        Some(self)
    }
    fn scrobbles(&self) -> Option<&dyn Scrobbles> {
        Some(self)
    }
    fn lyrics(&self) -> Option<&dyn LyricsSource> {
        Some(self)
    }
    fn similar(&self) -> Option<&dyn Similar> {
        Some(self)
    }
    fn covers(&self) -> Option<&dyn Covers> {
        Some(self)
    }
    fn streams(&self) -> Option<&dyn Streams> {
        Some(self)
    }
}

impl MusicLibrary for Subsonic {
    fn albums(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Album>>> {
        Box::pin(async move {
            let l: AlbumList = self
                .part(
                    "getAlbumList2",
                    &[
                        ("type", sort_type(sort).into()),
                        ("size", size.to_string()),
                        ("offset", offset.to_string()),
                    ],
                    "albumList2",
                )
                .await?;
            Ok(l.album.into_iter().map(RawAlbum::into_album).collect())
        })
    }

    fn artists(&self) -> BoxFuture<'_, Res<Vec<Artist>>> {
        Box::pin(async move {
            let i: Indexes = self.part("getArtists", &[], "artists").await?;
            Ok(i.index
                .into_iter()
                .flat_map(|x| x.artist)
                .map(RawArtist::into_artist)
                .collect())
        })
    }

    fn artist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Artist, Vec<Album>)>> {
        Box::pin(async move {
            let a: RawArtist = self
                .part("getArtist", &[("id", id.into())], "artist")
                .await?;
            Ok(a.split())
        })
    }

    fn album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<Track>)>> {
        Box::pin(async move {
            let a: RawAlbum = self.part("getAlbum", &[("id", id.into())], "album").await?;
            Ok(a.split())
        })
    }

    fn playlists(&self) -> BoxFuture<'_, Res<Vec<Playlist>>> {
        Box::pin(async move {
            let p: Playlists = self.part("getPlaylists", &[], "playlists").await?;
            Ok(p.playlist
                .into_iter()
                .map(RawPlaylist::into_playlist)
                .collect())
        })
    }

    fn playlist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Playlist, Vec<Track>)>> {
        Box::pin(async move {
            let p: RawPlaylist = self
                .part("getPlaylist", &[("id", id.into())], "playlist")
                .await?;
            Ok(p.split())
        })
    }

    fn track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Track>> {
        Box::pin(async move {
            let s: RawSong = self.part("getSong", &[("id", id.into())], "song").await?;
            if s.id.is_empty() {
                return Err(SourceError::BadReply);
            }
            Ok(s.into_track())
        })
    }

    fn search<'a>(&'a self, query: &'a str, count: u32) -> BoxFuture<'a, Res<SearchResult>> {
        Box::pin(async move {
            let n = count.to_string();
            let s: Search3 = self
                .part(
                    "search3",
                    &[
                        ("query", query.into()),
                        ("artistCount", n.clone()),
                        ("albumCount", n.clone()),
                        ("songCount", n),
                    ],
                    "searchResult3",
                )
                .await?;
            Ok(SearchResult {
                artists: s.artist.into_iter().map(RawArtist::into_artist).collect(),
                albums: s.album.into_iter().map(RawAlbum::into_album).collect(),
                tracks: s.song.into_iter().map(RawSong::into_track).collect(),
            })
        })
    }

    fn library_albums(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<SyncAlbum>>> {
        Box::pin(async move {
            let l: AlbumList = self
                .part(
                    "getAlbumList2",
                    &[
                        ("type", "alphabeticalByName".into()),
                        ("size", size.to_string()),
                        ("offset", offset.to_string()),
                    ],
                    "albumList2",
                )
                .await?;
            Ok(l.album.into_iter().map(RawAlbum::into_sync).collect())
        })
    }

    fn library_playlists(&self) -> BoxFuture<'_, Res<Vec<SyncPlaylist>>> {
        Box::pin(async move {
            let p: Playlists = self.part("getPlaylists", &[], "playlists").await?;
            Ok(p.playlist
                .into_iter()
                .map(|mut r| {
                    let changed = r.changed.take();
                    SyncPlaylist {
                        playlist: r.into_playlist(),
                        changed,
                    }
                })
                .collect())
        })
    }

    fn library_album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<SyncTrack>)>> {
        Box::pin(self.get_library_album(id))
    }

    fn library_tracks(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<SyncTrack>>> {
        Box::pin(self.get_library_tracks(offset, size))
    }

    fn genres(&self) -> BoxFuture<'_, Res<Vec<MusicGenre>>> {
        Box::pin(self.get_genres())
    }

    fn genre_albums<'a>(
        &'a self,
        genre: &'a str,
        offset: u32,
        size: u32,
    ) -> BoxFuture<'a, Res<Vec<Album>>> {
        Box::pin(self.get_genre_albums(genre, offset, size))
    }

    fn songs(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Track>>> {
        Box::pin(self.get_songs(sort, offset, size))
    }

    fn scan_status(&self) -> BoxFuture<'_, Res<Option<String>>> {
        Box::pin(async move {
            let v = self.call("getScanStatus", &[]).await?;
            Ok(v.get("scanStatus")
                .and_then(|s| s.get("lastScan"))
                .and_then(Value::as_str)
                .map(|s| s.chars().take(64).collect()))
        })
    }

    fn starred_tracks(&self) -> BoxFuture<'_, Res<Option<Vec<String>>>> {
        Box::pin(async move {
            let s: Search3 = self.part("getStarred2", &[], "starred2").await?;
            Ok(Some(s.song.into_iter().map(|x| x.id).collect()))
        })
    }
}
