//! Reads: album pages, artists, an album or playlist with its tracks,
//! one track, search, and cover ids for prefetch.

use std::collections::HashSet;

use rusqlite::{OptionalExtension, params_from_iter};

use super::Library;
use super::rows::{TRACK_COLS, album_row, artist_row, playlist_row, track_row};
use super::text::{fold, like_escape};
use crate::source::{Album, AlbumSort, Artist, Playlist, SearchResult, Track};

impl Library {
    pub(super) fn albums_where(&self, sql: &str, p: impl rusqlite::Params) -> Vec<Album> {
        let run = || -> rusqlite::Result<Vec<Album>> {
            let mut s = self.db.prepare_cached(sql)?;
            s.query_map(p, album_row)?.collect()
        };
        run().unwrap_or_default()
    }

    /// A page of albums. `seed` orders `Random` (the same seed, the same
    /// order: pages and the home shelf stay put until it changes).
    pub fn albums(&self, sort: AlbumSort, offset: u32, size: u32, seed: u64) -> Vec<Album> {
        self.albums_in(sort, None, offset, size, seed)
    }

    pub fn artists(&self) -> Vec<Artist> {
        let run = || -> rusqlite::Result<Vec<Artist>> {
            let sql = format!(
                "SELECT * FROM artists WHERE 1{} ORDER BY key",
                self.only_sql("account")
            );
            let mut s = self.db.prepare_cached(&sql)?;
            s.query_map([], artist_row)?.collect()
        };
        run().unwrap_or_default()
    }

    /// An artist and its albums (oldest first), then the albums of
    /// others it has tracks on (`release` `appears_on`); `None` when not
    /// stored.
    pub fn artist(&self, id: &str) -> Option<(Artist, Vec<Album>)> {
        let head = self
            .db
            .query_row("SELECT * FROM artists WHERE id = ?1", [id], artist_row)
            .optional()
            .ok()??;
        let mut albums = self.albums_where(
            "SELECT * FROM albums WHERE artist_id = ?1 ORDER BY year NULLS LAST, key",
            [id],
        );
        albums.extend(self.appears_on(id));
        Some((head, albums))
    }

    /// An album and its tracks; `None` when not stored or its tracks are
    /// not fetched yet.
    pub fn album(&self, id: &str) -> Option<(Album, Vec<Track>)> {
        let (head, ok) = self
            .db
            .query_row("SELECT * FROM albums WHERE id = ?1", [id], |r| {
                Ok((album_row(r)?, r.get::<_, bool>("tracks_ok")?))
            })
            .optional()
            .ok()??;
        if !ok {
            return None;
        }
        let run = || -> rusqlite::Result<Vec<Track>> {
            let mut s = self.db.prepare_cached(&format!(
                "SELECT {TRACK_COLS} FROM tracks t LEFT JOIN albums a ON a.id = t.album_id
                 WHERE t.album_id = ?1
                 ORDER BY COALESCE(t.disc, 1), t.track IS NULL, t.track, t.pos"
            ))?;
            s.query_map([id], track_row)?.collect()
        };
        Some((head, run().ok()?))
    }

    pub fn playlists(&self) -> Vec<Playlist> {
        let run = || -> rusqlite::Result<Vec<Playlist>> {
            let sql = format!(
                "SELECT * FROM playlists WHERE 1{} ORDER BY key",
                self.only_sql("account")
            );
            let mut s = self.db.prepare_cached(&sql)?;
            s.query_map([], playlist_row)?.collect()
        };
        run().unwrap_or_default()
    }

    pub fn playlist(&self, id: &str) -> Option<(Playlist, Vec<Track>)> {
        let (head, ok) = self
            .db
            .query_row("SELECT * FROM playlists WHERE id = ?1", [id], |r| {
                Ok((playlist_row(r)?, r.get::<_, bool>("tracks_ok")?))
            })
            .optional()
            .ok()??;
        if !ok {
            return None;
        }
        let run = || -> rusqlite::Result<Vec<Track>> {
            let mut s = self.db.prepare_cached(&format!(
                "SELECT {TRACK_COLS} FROM playlist_tracks t LEFT JOIN albums a ON a.id = t.album_id
                 WHERE t.playlist_id = ?1 ORDER BY t.pos"
            ))?;
            s.query_map([id], track_row)?.collect()
        };
        Some((head, run().ok()?))
    }

    pub fn track(&self, id: &str) -> Option<Track> {
        self.db
            .query_row(
                &format!(
                    "SELECT {TRACK_COLS} FROM tracks t LEFT JOIN albums a ON a.id = t.album_id
                     WHERE t.id = ?1"
                ),
                [id],
                track_row,
            )
            .optional()
            .ok()?
    }

    /// The album's cover id, if stored (tracks show it).
    pub fn album_cover(&self, album_id: &str) -> Option<String> {
        self.db
            .query_row("SELECT cover FROM albums WHERE id = ?1", [album_id], |r| {
                r.get(0)
            })
            .optional()
            .ok()?
            .flatten()
    }

    /// Every word of the query in the name (artists), name and artist
    /// (albums) or title, artist and album (tracks); case and accents
    /// ignored; names starting with the query first.
    pub fn search(&self, query: &str, count: u32) -> SearchResult {
        let q = fold(query.trim());
        let words: Vec<String> = q
            .split_whitespace()
            .map(|w| format!("%{}%", like_escape(w)))
            .collect();
        if words.is_empty() {
            return SearchResult::default();
        }
        let prefix = format!("{}%", like_escape(&q));
        let cond = |col: &str| {
            (0..words.len())
                .map(|i| format!("{col} LIKE ?{} ESCAPE '\\'", i + 3))
                .collect::<Vec<_>>()
                .join(" AND ")
        };
        let args = || {
            let mut v: Vec<String> = vec![prefix.clone(), count.to_string()];
            v.extend(words.iter().cloned());
            v
        };
        let artists = (|| -> rusqlite::Result<Vec<Artist>> {
            let sql = format!(
                "SELECT * FROM artists WHERE {}{} ORDER BY (key LIKE ?1 ESCAPE '\\') DESC, key LIMIT ?2",
                cond("key"),
                self.only_sql("account")
            );
            let mut s = self.db.prepare(&sql)?;
            s.query_map(params_from_iter(args()), artist_row)?.collect()
        })()
        .unwrap_or_default();
        let albums = (|| -> rusqlite::Result<Vec<Album>> {
            let sql = format!(
                "SELECT * FROM albums WHERE {}{} ORDER BY (key LIKE ?1 ESCAPE '\\') DESC, key LIMIT ?2",
                cond("skey"),
                self.only_sql("account")
            );
            let mut s = self.db.prepare(&sql)?;
            s.query_map(params_from_iter(args()), album_row)?.collect()
        })()
        .unwrap_or_default();
        let tracks = (|| -> rusqlite::Result<Vec<Track>> {
            let sql = format!(
                "SELECT {TRACK_COLS} FROM tracks t LEFT JOIN albums a ON a.id = t.album_id
                 WHERE {}{} ORDER BY (t.skey LIKE ?1 ESCAPE '\\') DESC, t.skey LIMIT ?2",
                cond("t.skey"),
                self.only_sql("t.account")
            );
            let mut s = self.db.prepare(&sql)?;
            s.query_map(params_from_iter(args()), track_row)?.collect()
        })()
        .unwrap_or_default();
        SearchResult {
            artists,
            albums,
            tracks,
        }
    }

    /// Cover ids of the first `n` albums by each sort (cover prefetch).
    pub fn cover_ids(&self, sorts: &[AlbumSort], n: u32, seed: u64) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for s in sorts {
            for a in self.albums(*s, 0, n, seed) {
                if let Some(c) = a.cover
                    && seen.insert(c.clone())
                {
                    out.push(c);
                }
            }
        }
        out
    }
}
