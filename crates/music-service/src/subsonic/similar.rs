//! Similar songs: `getSimilarSongs` (a track, album or artist id),
//! `getSimilarSongs2` (an artist id) and `getTopSongs` (an artist name).
//! Navidrome answers them from its agents (Last.fm, ListenBrainz) or an
//! AudioMuse plugin; without any it answers with no songs.

use serde::Deserialize;
use serde_json::Value;

use super::Subsonic;
use super::raw::RawSong;
use crate::source::{Res, SourceError, Track};

#[derive(Deserialize, Default)]
#[serde(default)]
struct Songs {
    song: Vec<RawSong>,
}

impl Subsonic {
    /// `method`'s songs under `key`; an empty or missing part is none.
    async fn songs_of(
        &self,
        method: &str,
        params: &[(&str, String)],
        key: &str,
    ) -> Res<Vec<Track>> {
        let v = self.call(method, params).await?;
        let songs: Songs = match v.get(key) {
            None | Some(Value::Null) => Songs::default(),
            Some(p) => serde_json::from_value(p.clone()).map_err(|_| SourceError::BadReply)?,
        };
        Ok(songs
            .song
            .into_iter()
            .filter(|s| !s.id.is_empty())
            .map(RawSong::into_track)
            .collect())
    }

    pub(super) async fn get_similar(&self, id: &str, count: u32) -> Res<Vec<Track>> {
        let p = [("id", id.to_string()), ("count", count.to_string())];
        self.songs_of("getSimilarSongs", &p, "similarSongs").await
    }

    pub(super) async fn get_similar2(&self, artist_id: &str, count: u32) -> Res<Vec<Track>> {
        let p = [("id", artist_id.to_string()), ("count", count.to_string())];
        self.songs_of("getSimilarSongs2", &p, "similarSongs2").await
    }

    pub(super) async fn get_top(&self, artist: &str, count: u32) -> Res<Vec<Track>> {
        let p = [("artist", artist.to_string()), ("count", count.to_string())];
        self.songs_of("getTopSongs", &p, "topSongs").await
    }
}
