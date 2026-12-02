//! The music app's lists from the store: albums by any sort within a
//! genre, songs by every sort, genres, top artists. Writes of genres too.

use rusqlite::params_from_iter;
use rusqlite::types::Value;
use spectra_music_core::model::MusicGenre;

use super::Library;
use super::rows::{TRACK_COLS, album_row, artist_row, track_row};
use super::text::fold;
use crate::source::{Album, AlbumSort, Artist, Track};

/// Placeholders in the order they are used, with their values.
#[derive(Default)]
pub(super) struct Args(Vec<Value>);

impl Args {
    pub(super) fn put(&mut self, v: impl Into<Value>) -> String {
        self.0.push(v.into());
        format!("?{}", self.0.len())
    }
}

/// A seeded order: the same seed, the same order (pages stay put).
pub(super) fn random_order(args: &mut Args, col: &str, seed: u64) -> String {
    let a = args.put((seed % 2_147_483_000) as i64 + 1);
    let b = args.put(((seed >> 31) % 2_147_483_000) as i64);
    format!("(({col} * {a} + {b}) % 2147483647)")
}

impl Library {
    pub(super) fn query<T>(
        &self,
        sql: &str,
        args: Args,
        f: fn(&rusqlite::Row) -> rusqlite::Result<T>,
    ) -> Vec<T> {
        let run = || -> rusqlite::Result<Vec<T>> {
            let mut s = self.db.prepare_cached(sql)?;
            s.query_map(params_from_iter(args.0), f)?.collect()
        };
        run().unwrap_or_else(|e| {
            eprintln!("music: library store: {e}");
            Vec::new()
        })
    }

    /// A page of albums, only `genre`'s when given.
    pub fn albums_in(
        &self,
        sort: AlbumSort,
        genre: Option<&str>,
        offset: u32,
        size: u32,
        seed: u64,
    ) -> Vec<Album> {
        let mut args = Args::default();
        let mut cond: Vec<String> = Vec::new();
        if let Some(g) = genre {
            let p = args.put(g.to_string());
            cond.push(format!(
                "id IN (SELECT album_id FROM album_genres WHERE genre = {p})"
            ));
        }
        let order = match sort {
            AlbumSort::Newest => "created DESC NULLS LAST, key".to_string(),
            AlbumSort::Recent => {
                cond.push("played IS NOT NULL".into());
                "played DESC".into()
            }
            AlbumSort::Frequent => {
                cond.push("play_count > 0".into());
                "play_count DESC, played DESC".into()
            }
            AlbumSort::Random => format!("{}, key", random_order(&mut args, "rowid", seed)),
            AlbumSort::Alpha => "key, artist".into(),
            AlbumSort::Starred => {
                cond.push("starred = 1".into());
                "starred_at DESC NULLS LAST, key".into()
            }
        };
        let filter = format!(
            "WHERE 1{}{}",
            self.only_sql("account"),
            cond.iter().map(|c| format!(" AND {c}")).collect::<String>()
        );
        let (l, o) = (args.put(size as i64), args.put(offset as i64));
        let sql = format!("SELECT * FROM albums {filter} ORDER BY {order} LIMIT {l} OFFSET {o}");
        self.query(&sql, args, album_row)
    }

    /// A page of songs (album tracks): `Newest` by date added, `Recent` by
    /// last played, `Frequent` by play count, `Starred` by star date,
    /// `Alpha` by title, `Random` seeded.
    pub fn songs(&self, sort: AlbumSort, offset: u32, size: u32, seed: u64) -> Vec<Track> {
        let mut args = Args::default();
        let (cond, order) = match sort {
            AlbumSort::Newest => ("", "t.created DESC NULLS LAST, t.skey".to_string()),
            AlbumSort::Recent => ("AND t.played IS NOT NULL", "t.played DESC".into()),
            AlbumSort::Frequent => (
                "AND t.play_count > 0",
                "t.play_count DESC, t.played DESC NULLS LAST".into(),
            ),
            AlbumSort::Random => ("", random_order(&mut args, "t.rowid", seed)),
            AlbumSort::Alpha => ("", "t.skey".into()),
            AlbumSort::Starred => (
                "AND t.starred = 1",
                "t.starred_at DESC NULLS LAST, t.skey".into(),
            ),
        };
        let filter = format!("WHERE 1{} {cond}", self.only_sql("t.account"));
        let (l, o) = (args.put(size as i64), args.put(offset as i64));
        let sql = format!(
            "SELECT {TRACK_COLS} FROM tracks t LEFT JOIN albums a ON a.id = t.album_id
             {filter} ORDER BY {order} LIMIT {l} OFFSET {o}"
        );
        self.query(&sql, args, track_row)
    }

    /// The most played artists: their albums' tracks' play counts summed;
    /// never-played artists left out.
    pub fn top_artists(&self, size: u32) -> Vec<Artist> {
        let mut args = Args::default();
        let l = args.put(size as i64);
        let sql = format!(
            "SELECT ar.*, SUM(t.play_count) AS plays FROM artists ar
               JOIN albums a ON a.artist_id = ar.id
               JOIN tracks t ON t.album_id = a.id
             WHERE t.play_count > 0{}
             GROUP BY ar.id ORDER BY plays DESC, ar.key LIMIT {l}",
            self.only_sql("ar.account")
        );
        self.query(&sql, args, artist_row)
    }

    /// Every genre, A-Z (case and accents ignored).
    pub fn genres(&self) -> Vec<MusicGenre> {
        // Merged across accounts: one row per name, counts summed.
        let sql = format!(
            "SELECT name, SUM(albums), SUM(songs) FROM genres WHERE 1{} GROUP BY name
             ORDER BY MIN(key), name",
            self.only_sql("account")
        );
        self.query(&sql, Args::default(), |r| {
            let name: String = r.get(0)?;
            Ok(MusicGenre {
                id: name.clone(),
                name,
                albums: r.get(1)?,
                songs: r.get(2)?,
            })
        })
    }

    /// An account's genres (`getGenres`), replacing what it had stored.
    pub fn put_genres(&mut self, account: &str, genres: &[MusicGenre]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM genres WHERE account = ?1", [account])?;
        {
            let mut put = tx.prepare(
                "INSERT OR REPLACE INTO genres(account, name, key, albums, songs)
                 VALUES (?5, ?1, ?2, ?3, ?4)",
            )?;
            for g in genres.iter().filter(|g| !g.name.is_empty()) {
                put.execute(rusqlite::params![
                    g.name,
                    fold(&g.name),
                    g.albums,
                    g.songs,
                    account
                ])?;
            }
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests;
