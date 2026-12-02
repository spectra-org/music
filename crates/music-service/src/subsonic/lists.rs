//! Subsonic calls for the music app's lists: genres, a genre's
//! albums, songs before the first sync, and what a sync keeps of each
//! track (dates, play count) and album (genres).

use serde::Deserialize;
use serde_json::Value;
use spectra_music_core::model::MusicGenre;

use super::Subsonic;
use super::raw::{AlbumList, RawAlbum, RawSong, Search3};
use crate::library::iso_ms;
use crate::source::{Album, AlbumSort, Res, SyncTrack, Track};

/// OpenSubsonic `genres: [{"name": "Rock"}]` on albums and songs.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct RawGenreRef {
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawGenre {
    value: String,
    song_count: u32,
    album_count: u32,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Genres {
    genre: Vec<RawGenre>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Songs {
    song: Vec<RawSong>,
}

fn date(v: &Option<Value>) -> Option<i64> {
    match v {
        Some(Value::String(s)) => iso_ms(s),
        _ => None,
    }
}

impl RawAlbum {
    /// Subsonic `genre` and OpenSubsonic `genres`, each once.
    pub(super) fn take_genres(&mut self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let names = self
            .genre
            .take()
            .into_iter()
            .chain(std::mem::take(&mut self.genres).into_iter().map(|g| g.name));
        for n in names {
            let n = n.trim().to_string();
            if !n.is_empty() && !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }
}

impl RawSong {
    fn into_sync(mut self) -> SyncTrack {
        let created = self.created.take().as_deref().and_then(iso_ms);
        let played = self.played.take().as_deref().and_then(iso_ms);
        let starred_at = date(&self.starred);
        let play_count = self.play_count.take().filter(|c| *c > 0);
        SyncTrack {
            track: self.into_track(),
            created,
            played,
            play_count,
            starred_at,
        }
    }
}

impl Subsonic {
    pub(super) async fn get_library_album(&self, id: &str) -> Res<(Album, Vec<SyncTrack>)> {
        let mut a: RawAlbum = self.part("getAlbum", &[("id", id.into())], "album").await?;
        let songs = std::mem::take(&mut a.song);
        let album = a.into_album();
        let tracks = songs
            .into_iter()
            .map(|s| {
                let mut t = s.into_sync();
                // One cover file per album.
                if album.cover.is_some() {
                    t.track.cover = album.cover.clone();
                }
                t
            })
            .collect();
        Ok((album, tracks))
    }

    /// A page of every song: `search3` with an empty query (Navidrome
    /// lists the whole library that way; Symfonium's full scan).
    pub(super) async fn get_library_tracks(&self, offset: u32, size: u32) -> Res<Vec<SyncTrack>> {
        let s: Search3 = self
            .part(
                "search3",
                &[
                    ("query", String::new()),
                    ("artistCount", "0".into()),
                    ("albumCount", "0".into()),
                    ("songCount", size.to_string()),
                    ("songOffset", offset.to_string()),
                ],
                "searchResult3",
            )
            .await?;
        Ok(s.song.into_iter().map(RawSong::into_sync).collect())
    }

    pub(super) async fn get_genres(&self) -> Res<Vec<MusicGenre>> {
        let g: Genres = self.part("getGenres", &[], "genres").await?;
        Ok(g.genre
            .into_iter()
            .filter(|g| !g.value.trim().is_empty())
            .map(|g| MusicGenre {
                id: g.value.clone(),
                name: g.value,
                albums: g.album_count,
                songs: g.song_count,
            })
            .collect())
    }

    pub(super) async fn get_genre_albums(
        &self,
        genre: &str,
        offset: u32,
        size: u32,
    ) -> Res<Vec<Album>> {
        let l: AlbumList = self
            .part(
                "getAlbumList2",
                &[
                    ("type", "byGenre".into()),
                    ("genre", genre.into()),
                    ("size", size.to_string()),
                    ("offset", offset.to_string()),
                ],
                "albumList2",
            )
            .await?;
        Ok(l.album.into_iter().map(RawAlbum::into_album).collect())
    }

    /// Before the first sync: random and starred as asked (`getRandomSongs`,
    /// `getStarred2`), every other sort in the server's order (`search3`
    /// with an empty query lists every song on Navidrome).
    pub(super) async fn get_songs(
        &self,
        sort: AlbumSort,
        offset: u32,
        size: u32,
    ) -> Res<Vec<Track>> {
        let songs = match sort {
            AlbumSort::Random => {
                let s: Songs = self
                    .part(
                        "getRandomSongs",
                        &[("size", size.to_string())],
                        "randomSongs",
                    )
                    .await?;
                s.song
            }
            AlbumSort::Starred => {
                let s: Search3 = self.part("getStarred2", &[], "starred2").await?;
                s.song
                    .into_iter()
                    .skip(offset as usize)
                    .take(size as usize)
                    .collect()
            }
            _ => {
                let s: Search3 = self
                    .part(
                        "search3",
                        &[
                            ("query", String::new()),
                            ("artistCount", "0".into()),
                            ("albumCount", "0".into()),
                            ("songCount", size.to_string()),
                            ("songOffset", offset.to_string()),
                        ],
                        "searchResult3",
                    )
                    .await?;
                s.song
            }
        };
        Ok(songs.into_iter().map(RawSong::into_track).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_genres_once_each() {
        let mut a: RawAlbum = serde_json::from_str(
            r#"{"id":"a","genre":"Rock","genres":[{"name":"Rock"},{"name":"Jazz"},{"name":" "}]}"#,
        )
        .unwrap();
        assert_eq!(a.take_genres(), ["Rock", "Jazz"]);
        let mut b: RawAlbum = serde_json::from_str(r#"{"id":"b"}"#).unwrap();
        assert!(b.take_genres().is_empty());
    }

    #[test]
    fn release_types() {
        let a: RawAlbum =
            serde_json::from_str(r#"{"id":"a","songCount":10,"releaseTypes":["EP"]}"#).unwrap();
        assert_eq!(a.into_album().item.release, "ep");
        let a: RawAlbum =
            serde_json::from_str(r#"{"id":"a","songCount":10,"isCompilation":true}"#).unwrap();
        assert_eq!(a.into_album().item.release, "compilation");
        let a: RawAlbum = serde_json::from_str(r#"{"id":"a","songCount":2}"#).unwrap();
        assert_eq!(a.into_album().item.release, "single");
    }

    #[test]
    fn album_year_prefers_the_original_release() {
        let year = |j: &str| {
            serde_json::from_str::<RawAlbum>(j)
                .unwrap()
                .into_album()
                .item
                .year
        };
        // OpenSubsonic (Navidrome): a remaster keeps its first year.
        assert_eq!(
            year(r#"{"id":"a","year":2023,"originalReleaseDate":{"year":2003,"month":9}}"#),
            Some(2003)
        );
        // An empty or zero original date: the plain year.
        assert_eq!(
            year(r#"{"id":"a","year":2003,"originalReleaseDate":{}}"#),
            Some(2003)
        );
        assert_eq!(
            year(r#"{"id":"a","year":2003,"originalReleaseDate":{"year":0}}"#),
            Some(2003)
        );
        // No year at all, or 0: none.
        assert_eq!(year(r#"{"id":"a","year":0}"#), None);
        assert_eq!(year(r#"{"id":"a"}"#), None);
    }

    #[test]
    fn song_dates_and_counts() {
        let s: RawSong = serde_json::from_str(
            r#"{"id":"s","created":"1970-01-01T00:00:02Z","played":"1970-01-01T00:00:03Z","playCount":4,"starred":"1970-01-01T00:00:05Z"}"#,
        )
        .unwrap();
        let t = s.into_sync();
        assert_eq!(
            (t.created, t.played, t.play_count, t.starred_at),
            (Some(2000), Some(3000), Some(4), Some(5000))
        );
        assert!(t.track.item.starred);
        let s: RawSong = serde_json::from_str(r#"{"id":"s","playCount":0}"#).unwrap();
        let t = s.into_sync();
        assert_eq!((t.created, t.play_count, t.starred_at), (None, None, None));
    }
}
