//! Suggestions from the store: autoplay's fallbacks when the server
//! knows no similar songs: tracks of the seeds' genres, then of their
//! decade, then any (`songs` random), each in a seeded random order.

use super::Library;
use super::lists::{Args, random_order};
use super::rows::{TRACK_COLS, track_row};
use crate::source::Track;

impl Library {
    /// The genres of these albums and of these artists' albums.
    pub fn genres_of(&self, albums: &[String], artists: &[String]) -> Vec<String> {
        if albums.is_empty() && artists.is_empty() {
            return Vec::new();
        }
        let mut args = Args::default();
        let al = list(&mut args, albums);
        let ar = list(&mut args, artists);
        let sql = format!(
            "SELECT DISTINCT g.genre FROM album_genres g JOIN albums a ON a.id = g.album_id
             WHERE a.id IN ({al}) OR a.artist_id IN ({ar}) ORDER BY g.genre"
        );
        self.query(&sql, args, |r| r.get(0))
    }

    /// `n` random tracks of albums in any of `genres`.
    pub fn tracks_in_genres(&self, genres: &[String], n: u32, seed: u64) -> Vec<Track> {
        if genres.is_empty() {
            return Vec::new();
        }
        let mut args = Args::default();
        let g = list(&mut args, genres);
        let order = random_order(&mut args, "t.rowid", seed);
        let l = args.put(n as i64);
        let sql = format!(
            "SELECT {TRACK_COLS} FROM tracks t JOIN albums a ON a.id = t.album_id
             WHERE t.album_id IN (SELECT album_id FROM album_genres WHERE genre IN ({g}))
             ORDER BY {order} LIMIT {l}"
        );
        self.query(&sql, args, track_row)
    }

    /// `n` random tracks from the years `from..=to` (the track's year, else
    /// its album's).
    pub fn tracks_in_years(&self, from: u32, to: u32, n: u32, seed: u64) -> Vec<Track> {
        let mut args = Args::default();
        let (f, t) = (args.put(from as i64), args.put(to as i64));
        let order = random_order(&mut args, "t.rowid", seed);
        let l = args.put(n as i64);
        let sql = format!(
            "SELECT {TRACK_COLS} FROM tracks t LEFT JOIN albums a ON a.id = t.album_id
             WHERE COALESCE(t.year, a.year) BETWEEN {f} AND {t}
             ORDER BY {order} LIMIT {l}"
        );
        self.query(&sql, args, track_row)
    }

    /// `n` random tracks by the artist (its albums' and its own tracks).
    pub fn artist_tracks(&self, artist_id: &str, n: u32, seed: u64) -> Vec<Track> {
        let mut args = Args::default();
        let a = args.put(artist_id.to_string());
        let order = random_order(&mut args, "t.rowid", seed);
        let l = args.put(n as i64);
        let sql = format!(
            "SELECT {TRACK_COLS} FROM tracks t LEFT JOIN albums a ON a.id = t.album_id
             WHERE t.artist_id = {a} OR a.artist_id = {a}
             ORDER BY {order} LIMIT {l}"
        );
        self.query(&sql, args, track_row)
    }
}

/// Placeholders for each of `items` (`NULL` for none: matches nothing).
fn list(args: &mut Args, items: &[String]) -> String {
    if items.is_empty() {
        return "NULL".into();
    }
    items
        .iter()
        .map(|i| args.put(i.clone()))
        .collect::<Vec<_>>()
        .join(", ")
}
