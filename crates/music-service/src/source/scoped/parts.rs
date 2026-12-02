//! `Scoped`'s feature parts: stars, scrobbles, lyrics, similar, covers,
//! streams; ids in lose the prefix, tracks out get it.

use spectra_music_core::model::MusicLyrics;

use super::Scoped;
use crate::source::{
    BoxFuture, Covers, LyricsQuery, LyricsSource, Opened, Res, Scrobbles, Similar, SourceError,
    StarKind, Stars, Streams, Track,
};

fn gone<T>() -> Res<T> {
    Err(SourceError::Unsupported)
}

impl Stars for Scoped {
    fn star<'a>(&'a self, id: &'a str, kind: StarKind, on: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.inner.stars() {
                Some(s) => s.star(self.inn(id), kind, on).await,
                None => gone(),
            }
        })
    }
}

impl Scrobbles for Scoped {
    fn scrobble<'a>(&'a self, id: &'a str, at_ms: u64, submission: bool) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.inner.scrobbles() {
                Some(s) => s.scrobble(self.inn(id), at_ms, submission).await,
                None => gone(),
            }
        })
    }
}

impl LyricsSource for Scoped {
    fn lyrics_for<'a>(&'a self, q: &'a LyricsQuery) -> BoxFuture<'a, Res<Vec<MusicLyrics>>> {
        Box::pin(async move {
            let Some(l) = self.inner.lyrics() else {
                return gone();
            };
            let q = LyricsQuery {
                id: self.inn(&q.id).to_string(),
                ..q.clone()
            };
            l.lyrics_for(&q).await
        })
    }
}

impl Similar for Scoped {
    fn similar_songs<'a>(&'a self, id: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(async move {
            match self.inner.similar() {
                Some(s) => Ok(self.o_tracks(s.similar_songs(self.inn(id), count).await?)),
                None => gone(),
            }
        })
    }

    fn similar_songs2<'a>(
        &'a self,
        artist_id: &'a str,
        count: u32,
    ) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(async move {
            match self.inner.similar() {
                Some(s) => Ok(self.o_tracks(s.similar_songs2(self.inn(artist_id), count).await?)),
                None => gone(),
            }
        })
    }

    fn top_songs<'a>(&'a self, artist: &'a str, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(async move {
            match self.inner.similar() {
                Some(s) => Ok(self.o_tracks(s.top_songs(artist, count).await?)),
                None => gone(),
            }
        })
    }
}

impl Covers for Scoped {
    fn cover<'a>(&'a self, cover_id: &'a str, size: u32) -> BoxFuture<'a, Res<Vec<u8>>> {
        Box::pin(async move {
            match self.inner.covers() {
                Some(c) => c.cover(self.inn(cover_id), size).await,
                None => gone(),
            }
        })
    }
}

impl Streams for Scoped {
    fn stream_url(&self, id: &str) -> String {
        self.inner
            .streams()
            .map(|s| s.stream_url(self.inn(id)))
            .unwrap_or_default()
    }

    fn stream_headers(&self) -> Vec<String> {
        self.inner
            .streams()
            .map(|s| s.stream_headers())
            .unwrap_or_default()
    }

    fn open<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Option<Opened>>> {
        Box::pin(async move {
            match self.inner.streams() {
                Some(s) => s.open(self.inn(id)).await,
                None => Ok(None),
            }
        })
    }
}
