//! `Subsonic`'s feature parts: stars, scrobbles, covers, lyrics,
//! similar songs and streams, each the port's trait of that capability.

use spectra_music_core::model::MusicLyrics;
use spectra_rt::BoxFuture;

use super::Subsonic;
use super::reply::check;
use crate::lyrics::{self, Query};
use crate::source::{
    Covers, LyricsSource, Res, Scrobbles, Similar, SourceError, StarKind, Stars, Streams, Track,
};

impl Stars for Subsonic {
    fn star<'a>(&'a self, id: &'a str, kind: StarKind, on: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let key = match kind {
                StarKind::Track => "id",
                StarKind::Album => "albumId",
                StarKind::Artist => "artistId",
            };
            let method = if on { "star" } else { "unstar" };
            self.call(method, &[(key, id.into())]).await.map(drop)
        })
    }
}

impl Scrobbles for Subsonic {
    fn scrobble<'a>(&'a self, id: &'a str, at_ms: u64, submission: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            self.call(
                "scrobble",
                &[
                    ("id", id.into()),
                    ("time", at_ms.to_string()),
                    ("submission", submission.to_string()),
                ],
            )
            .await
            .map(drop)
        })
    }
}

impl Covers for Subsonic {
    fn cover<'a>(&'a self, cover_id: &'a str, size: u32) -> BoxFuture<'a, Res<Vec<u8>>> {
        Box::pin(async move {
            let r = self
                .get(
                    "getCoverArt",
                    &[("id", cover_id.into()), ("size", size.to_string())],
                )
                .await?;
            let image = r
                .content_type
                .as_deref()
                .is_some_and(|c| c.starts_with("image/"));
            if (200..300).contains(&r.status) && image && !r.body.is_empty() {
                return Ok(r.body);
            }
            // An error comes back as a Subsonic reply.
            check(&r)?;
            Err(SourceError::BadReply)
        })
    }
}

impl LyricsSource for Subsonic {
    fn lyrics_for<'a>(&'a self, q: &'a Query) -> BoxFuture<'a, Res<Vec<MusicLyrics>>> {
        Box::pin(async move {
            let found = if self.song_lyrics().await? {
                self.call("getLyricsBySongId", &[("id", q.id.clone())])
                    .await
                    .map(|v| lyrics::server::structured(&v))
            } else if q.artist.is_empty() || q.title.is_empty() {
                Ok(Vec::new())
            } else {
                self.call(
                    "getLyrics",
                    &[("artist", q.artist.clone()), ("title", q.title.clone())],
                )
                .await
                .map(|v| lyrics::server::plain(&v).into_iter().collect())
            };
            match found {
                Err(SourceError::NotFound) => Ok(Vec::new()),
                r => r,
            }
        })
    }
}

impl Similar for Subsonic {
    fn similar_songs<'a>(&'a self, id: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(self.get_similar(id, count))
    }

    fn similar_songs2<'a>(&'a self, id: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(self.get_similar2(id, count))
    }

    fn top_songs<'a>(&'a self, artist: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(self.get_top(artist, count))
    }
}

impl Streams for Subsonic {
    fn stream_url(&self, id: &str) -> String {
        let mut p = vec![("id", id.to_string())];
        if let Some(b) = self.max_bit_rate {
            p.push(("maxBitRate", b.to_string()));
        }
        if let Some(f) = &self.format {
            p.push(("format", f.clone()));
        }
        self.url("stream", &p)
    }

    fn stream_headers(&self) -> Vec<String> {
        self.proxy
            .iter()
            .map(|b| format!("Authorization: {}", b.header()))
            .collect()
    }
}
