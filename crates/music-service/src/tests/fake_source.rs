//! The fake library behind the tests: three tracks on album `a1`, optional
//! playlist, lyrics, covers and failures switched on per test.

use super::*;

pub(super) fn track(id: &str, album: &str, secs: u32) -> Track {
    Covered::new(
        MusicTrack {
            id: id.into(),
            title: format!("Title {id}"),
            artist: "Artist".into(),
            album: "Album".into(),
            album_id: Some(album.into()),
            duration: secs,
            ..Default::default()
        },
        Some(format!("al-{album}")),
    )
}

#[derive(Default)]
pub(super) struct FakeSource {
    pub(super) tracks: Vec<Track>,
    pub(super) scrobbles: Mutex<Vec<(String, bool)>>,
    pub(super) stars: Mutex<Vec<(String, StarKind, bool)>>,
    pub(super) fail: Mutex<Option<SourceError>>,
    pub(super) covers: Mutex<Vec<String>>,
    /// Cover fetches fail (a server error) while set.
    pub(super) cover_fail: Mutex<bool>,
    /// Library listings (`library_albums` calls) and `album` calls.
    pub(super) listings: AtomicU64,
    pub(super) album_calls: AtomicU64,
    /// The library listing's album cover id (Navidrome: changes with updatedAt).
    pub(super) album_cover: Mutex<String>,
    /// Lyrics by track id and how often they were asked for.
    pub(super) lyrics:
        Mutex<std::collections::HashMap<String, Vec<spectra_music_core::model::MusicLyrics>>>,
    pub(super) lyrics_calls: AtomicU64,
    /// The library listing fails (no sync: lists come from the server).
    pub(super) listing_fail: Mutex<bool>,
    /// Library calls asked of the server, by method (caching test).
    pub(super) asked: Mutex<Vec<&'static str>>,
    /// Serves one playlist, `p1` (else none).
    pub(super) with_playlist: Mutex<bool>,
    /// Similar songs by call: `s:<id>`, `s2:<artist id>`, `top:<name>`.
    pub(super) similar: Mutex<std::collections::HashMap<String, Vec<Track>>>,
}

impl FakeSource {
    pub(super) fn lib() -> Self {
        Self {
            tracks: vec![
                track("t1", "a1", 100),
                track("t2", "a1", 100),
                track("t3", "a1", 20),
            ],
            album_cover: Mutex::new("al-a1".into()),
            ..Default::default()
        }
    }

    fn similar_of(&self, key: String) -> Res<Vec<Track>> {
        self.asked("similar");
        Ok(self
            .similar
            .lock()
            .unwrap()
            .get(&key)
            .cloned()
            .unwrap_or_default())
    }

    fn asked(&self, what: &'static str) {
        self.asked.lock().unwrap().push(what);
    }

    fn check(&self) -> Res<()> {
        match self.fail.lock().unwrap().clone() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn playlist_of(&self) -> Playlist {
        Covered::new(
            MusicPlaylist {
                id: "p1".into(),
                name: "Mix".into(),
                songs: self.tracks.len() as u32,
                ..Default::default()
            },
            None,
        )
    }

    fn album_of(&self) -> Album {
        Covered::new(
            MusicAlbum {
                id: "a1".into(),
                name: "Album".into(),
                artist_id: Some("ar1".into()),
                songs: self.tracks.len() as u32,
                play_count: Some(3),
                ..Default::default()
            },
            Some(self.album_cover.lock().unwrap().clone()),
        )
    }
}

/// Every part of the port, like the Subsonic adapter.
macro_rules! all_parts {
    () => {
        fn music(&self) -> Option<&dyn crate::source::MusicLibrary> {
            Some(self)
        }
        fn stars(&self) -> Option<&dyn crate::source::Stars> {
            Some(self)
        }
        fn scrobbles(&self) -> Option<&dyn crate::source::Scrobbles> {
            Some(self)
        }
        fn lyrics(&self) -> Option<&dyn crate::source::LyricsSource> {
            Some(self)
        }
        fn similar(&self) -> Option<&dyn crate::source::Similar> {
            Some(self)
        }
        fn covers(&self) -> Option<&dyn crate::source::Covers> {
            Some(self)
        }
        fn streams(&self) -> Option<&dyn crate::source::Streams> {
            Some(self)
        }
    };
}

impl Provider for FakeSource {
    fn identity(&self) -> &crate::source::Identity {
        static ID: std::sync::OnceLock<crate::source::Identity> = std::sync::OnceLock::new();
        ID.get_or_init(|| crate::source::Identity {
            account: "fake".into(),
            kind: crate::source::ProviderKind::Subsonic,
        })
    }
    fn capabilities(&self) -> crate::source::Capabilities {
        crate::source::Capabilities::new(
            &[spectra_music_core::model::MediaKind::Music],
            &crate::subsonic::FEATURES,
        )
    }
    fn ping(&self) -> BoxFuture<'_, Res<ServerInfo>> {
        Box::pin(async move {
            self.check()?;
            Ok(ServerInfo {
                version: Some("0.55.0".into()),
                open_subsonic: true,
            })
        })
    }
    all_parts!();
}

impl MusicLibrary for FakeSource {
    fn albums(&self, _: AlbumSort, _: u32, size: u32) -> BoxFuture<'_, Res<Vec<Album>>> {
        Box::pin(async move {
            self.asked("albums");
            self.check()?;
            Ok(vec![self.album_of()]
                .into_iter()
                .take(size as usize)
                .collect())
        })
    }
    fn artists(&self) -> BoxFuture<'_, Res<Vec<Artist>>> {
        Box::pin(async move {
            self.asked("artists");
            self.check()?;
            Ok(vec![Covered::new(
                MusicArtist {
                    id: "ar1".into(),
                    name: "Artist".into(),
                    albums: 1,
                    ..Default::default()
                },
                Some("ar-webp".into()),
            )])
        })
    }
    fn artist<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Res<(Artist, Vec<Album>)>> {
        Box::pin(async move {
            self.asked("artist");
            self.check()?;
            let a = self.artists().await?.remove(0);
            Ok((a, vec![self.album_of()]))
        })
    }
    fn album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<Track>)>> {
        Box::pin(async move {
            self.asked("album");
            self.album_calls.fetch_add(1, Ordering::Relaxed);
            self.check()?;
            if id != "a1" {
                return Err(SourceError::NotFound);
            }
            Ok((self.album_of(), self.tracks.clone()))
        })
    }
    fn playlists(&self) -> BoxFuture<'_, Res<Vec<Playlist>>> {
        Box::pin(async move {
            self.asked("playlists");
            Ok(if *self.with_playlist.lock().unwrap() {
                vec![self.playlist_of()]
            } else {
                Vec::new()
            })
        })
    }
    fn playlist<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Res<(Playlist, Vec<Track>)>> {
        Box::pin(async move {
            self.asked("playlist");
            Ok((self.playlist_of(), self.tracks.clone()))
        })
    }
    fn track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Track>> {
        Box::pin(async move {
            self.asked("track");
            self.check()?;
            self.tracks
                .iter()
                .find(|t| t.item.id == id)
                .cloned()
                .ok_or(SourceError::NotFound)
        })
    }
    fn search<'a>(&'a self, _: &'a str, _: u32) -> BoxFuture<'a, Res<SearchResult>> {
        Box::pin(async move {
            self.asked("search");
            Ok(SearchResult {
                tracks: self.tracks.clone(),
                ..Default::default()
            })
        })
    }
    fn library_albums(
        &self,
        offset: u32,
        size: u32,
    ) -> BoxFuture<'_, Res<Vec<crate::source::SyncAlbum>>> {
        Box::pin(async move {
            self.listings.fetch_add(1, Ordering::Relaxed);
            if *self.listing_fail.lock().unwrap() {
                return Err(SourceError::Server);
            }
            Ok(self
                .albums(AlbumSort::Alpha, offset, size)
                .await?
                .into_iter()
                .map(crate::source::SyncAlbum::plain)
                .map(|mut a| {
                    a.genres = vec!["Rock".into()];
                    a
                })
                .collect())
        })
    }
    fn library_album<'a>(
        &'a self,
        id: &'a str,
    ) -> BoxFuture<'a, Res<(Album, Vec<crate::source::SyncTrack>)>> {
        Box::pin(async move {
            let (a, t) = self.album(id).await?;
            // t1 played once, t2 twice, t3 three times (sorts).
            let t = t
                .into_iter()
                .zip(1u64..)
                .map(|(track, n)| crate::source::SyncTrack {
                    track,
                    created: Some(n as i64 * 1000),
                    played: Some(n as i64 * 2000),
                    play_count: Some(n),
                    starred_at: None,
                })
                .collect();
            Ok((a, t))
        })
    }
    fn genres(&self) -> BoxFuture<'_, Res<Vec<spectra_music_core::model::MusicGenre>>> {
        Box::pin(async move {
            self.asked("genres");
            self.check()?;
            Ok(vec![spectra_music_core::model::MusicGenre {
                id: "Rock".into(),
                name: "Rock".into(),
                albums: 1,
                songs: 3,
            }])
        })
    }
    fn genre_albums<'a>(
        &'a self,
        genre: &'a str,
        _: u32,
        _: u32,
    ) -> BoxFuture<'a, Res<Vec<Album>>> {
        Box::pin(async move {
            self.asked("genre_albums");
            self.check()?;
            Ok(if genre == "Rock" {
                vec![self.album_of()]
            } else {
                vec![]
            })
        })
    }
    fn songs(&self, _: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Track>>> {
        Box::pin(async move {
            self.asked("songs");
            self.check()?;
            Ok(self
                .tracks
                .iter()
                .skip(offset as usize)
                .take(size as usize)
                .cloned()
                .collect())
        })
    }
}

impl Stars for FakeSource {
    fn star<'a>(&'a self, id: &'a str, kind: StarKind, on: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            self.check()?;
            self.stars.lock().unwrap().push((id.into(), kind, on));
            Ok(())
        })
    }
}

impl Scrobbles for FakeSource {
    fn scrobble<'a>(&'a self, id: &'a str, _: u64, submission: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            self.scrobbles.lock().unwrap().push((id.into(), submission));
            Ok(())
        })
    }
}

impl Covers for FakeSource {
    fn cover<'a>(&'a self, id: &'a str, _: u32) -> BoxFuture<'a, Res<Vec<u8>>> {
        Box::pin(async move {
            self.covers.lock().unwrap().push(id.into());
            if *self.cover_fail.lock().unwrap() {
                return Err(SourceError::Server);
            }
            Ok(if id.contains("webp") {
                b"RIFF\0\0\0\0WEBPVP8 ".to_vec()
            } else {
                JPEG.to_vec()
            })
        })
    }
}

impl LyricsSource for FakeSource {
    fn lyrics_for<'a>(
        &'a self,
        q: &'a crate::lyrics::Query,
    ) -> BoxFuture<'a, Res<Vec<spectra_music_core::model::MusicLyrics>>> {
        Box::pin(async move {
            self.lyrics_calls.fetch_add(1, Ordering::Relaxed);
            self.check()?;
            Ok(self
                .lyrics
                .lock()
                .unwrap()
                .get(&q.id)
                .cloned()
                .unwrap_or_default())
        })
    }
}

impl Similar for FakeSource {
    fn similar_songs<'a>(&'a self, id: &'a str, _: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        let r = self.similar_of(format!("s:{id}"));
        Box::pin(async move { r })
    }
    fn similar_songs2<'a>(&'a self, id: &'a str, _: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        let r = self.similar_of(format!("s2:{id}"));
        Box::pin(async move { r })
    }
    fn top_songs<'a>(&'a self, name: &'a str, _: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        let r = self.similar_of(format!("top:{name}"));
        Box::pin(async move { r })
    }
}

impl Streams for FakeSource {
    fn stream_url(&self, id: &str) -> String {
        format!("https://m.invalid/rest/stream?id={id}")
    }
    fn stream_headers(&self) -> Vec<String> {
        vec!["Authorization: Basic x".into()]
    }
}
