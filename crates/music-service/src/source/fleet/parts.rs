//! `Fleet`'s feature parts: each call goes to the account owning the id.

use spectra_music_core::model::MusicLyrics;

use super::Fleet;
use super::merge::{gather, interleave};
use crate::source::{
    BoxFuture, Covers, LyricsQuery, LyricsSource, Provider, Res, Scrobbles, Similar, SourceError,
    StarKind, Stars, Streams, Track,
};

fn no<T>() -> Res<T> {
    Err(SourceError::Unsupported)
}

impl Stars for Fleet {
    fn star<'a>(&'a self, id: &'a str, kind: StarKind, on: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.route(id)?.stars() {
                Some(s) => s.star(id, kind, on).await,
                None => no(),
            }
        })
    }
}

impl Scrobbles for Fleet {
    fn scrobble<'a>(&'a self, id: &'a str, at_ms: u64, submission: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.route(id)?.scrobbles() {
                Some(s) => s.scrobble(id, at_ms, submission).await,
                None => no(),
            }
        })
    }
}

impl LyricsSource for Fleet {
    fn lyrics_for<'a>(&'a self, q: &'a LyricsQuery) -> BoxFuture<'a, Res<Vec<MusicLyrics>>> {
        Box::pin(async move {
            match self.route(&q.id)?.lyrics() {
                Some(l) => l.lyrics_for(q).await,
                // No lyrics part: none from the server (LRCLIB may still).
                None => Ok(Vec::new()),
            }
        })
    }
}

impl Similar for Fleet {
    fn similar_songs<'a>(&'a self, id: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(async move {
            match self.route(id)?.similar() {
                Some(s) => s.similar_songs(id, count).await,
                None => Ok(Vec::new()),
            }
        })
    }

    fn similar_songs2<'a>(
        &'a self,
        artist_id: &'a str,
        count: u32,
    ) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(async move {
            match self.route(artist_id)?.similar() {
                Some(s) => s.similar_songs2(artist_id, count).await,
                None => Ok(Vec::new()),
            }
        })
    }

    /// By name: every provider with the part is asked.
    fn top_songs<'a>(&'a self, artist: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members() {
                if let Some(s) = m.similar() {
                    r.push(s.top_songs(artist, count).await);
                }
            }
            let mut t = interleave(gather(r)?);
            t.truncate(count as usize);
            Ok(t)
        })
    }
}

impl Covers for Fleet {
    fn cover<'a>(&'a self, cover_id: &'a str, size: u32) -> BoxFuture<'a, Res<Vec<u8>>> {
        Box::pin(async move {
            match self.route(cover_id)?.covers() {
                Some(c) => c.cover(cover_id, size).await,
                None => no(),
            }
        })
    }
}

impl Streams for Fleet {
    fn stream_url(&self, id: &str) -> String {
        self.route(id)
            .ok()
            .and_then(|m| m.streams().map(|s| s.stream_url(id)))
            .unwrap_or_default()
    }

    /// The default account's headers; `headers_for` is per item.
    fn stream_headers(&self) -> Vec<String> {
        self.members
            .first()
            .and_then(|m| m.streams().map(|s| s.stream_headers()))
            .unwrap_or_default()
    }
}

impl Fleet {
    /// The headers the player must send for this item (its account's).
    pub fn headers_for(&self, id: &str) -> Vec<String> {
        self.route(id)
            .ok()
            .and_then(|m| m.streams().map(|s| s.stream_headers()))
            .unwrap_or_default()
    }
}
