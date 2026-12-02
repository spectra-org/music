//! Podcasts and audiobooks in the store: books, shows and
//! episodes as the model's JSON (`books`, `shows`, `episodes`), and every
//! item's progress (`progress`). A sync replaces one account's rows; a
//! book's detail (chapters) is kept when a later listing has none. Reads
//! (`reads.rs`) attach the progress.

use rusqlite::{OptionalExtension, params};
use spectra_music_core::model::{
    Audiobook, MediaKind, MediaProgress, MusicTrack, PodcastEpisode, PodcastShow,
};

use super::Library;
use super::text::fold;
use crate::source::{Covered, Track};

mod by_hand;
mod counts;
mod groups;
mod listening;
mod order;
mod reads;
mod shows;

pub use by_hand::series_key;
pub use counts::SpokenCounts;
pub use listening::{Orders, in_order};
pub use reads::BookQuery;

/// A book as a playable entry of the queue (the whole book is one entry).
pub fn book_track(b: &Audiobook) -> Track {
    let t = MusicTrack {
        id: b.id.clone(),
        account: b.account.clone(),
        media: MediaKind::Audiobook,
        title: b.title.clone(),
        artist: b.authors.join(", "),
        album: b.series.clone().unwrap_or_else(|| b.title.clone()),
        duration: b.duration,
        cover: b.cover.clone(),
        ..Default::default()
    };
    Covered::new(t, b.cover.clone())
}

/// An episode as a playable entry: its show as artist and album.
pub fn episode_track(e: &PodcastEpisode) -> Track {
    let t = MusicTrack {
        id: e.id.clone(),
        account: e.account.clone(),
        media: MediaKind::Podcast,
        title: e.title.clone(),
        artist: e.show.clone(),
        album: e.show.clone(),
        duration: e.duration,
        cover: e.cover.clone(),
        ..Default::default()
    };
    Covered::new(t, e.cover.clone())
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

impl Library {
    /// One account's books after a sync: the others' stay, gone ones go.
    pub fn put_books(&mut self, account: &str, books: &[Audiobook]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut old = tx.prepare("SELECT json FROM books WHERE id = ?1")?;
            let mut put = tx.prepare(
                "INSERT OR REPLACE INTO books(id, account, key, json) VALUES (?1, ?2, ?3, ?4)",
            )?;
            tx.execute(
                "CREATE TEMP TABLE IF NOT EXISTS seen_books(id TEXT PRIMARY KEY)",
                [],
            )?;
            tx.execute("DELETE FROM seen_books", [])?;
            for b in books {
                let mut b = b.clone();
                b.progress = None;
                // A listing has no chapters: the ones a detail brought stay.
                if b.chapters.is_empty() {
                    let was: Option<String> = old.query_row([&b.id], |r| r.get(0)).optional()?;
                    if let Some(w) = was.and_then(|w| serde_json::from_str::<Audiobook>(&w).ok()) {
                        b.chapters = w.chapters;
                    }
                }
                put.execute(params![b.id, account, fold(&b.title), json(&b)])?;
                tx.execute("INSERT OR IGNORE INTO seen_books(id) VALUES (?1)", [&b.id])?;
            }
        }
        tx.execute(
            "DELETE FROM books WHERE account = ?1 AND id NOT IN (SELECT id FROM seen_books)",
            [account],
        )?;
        tx.commit()
    }

    /// A book's detail (with chapters), kept.
    pub fn keep_book(&mut self, b: &Audiobook) -> rusqlite::Result<()> {
        let mut b = b.clone();
        b.progress = None;
        self.db.execute(
            "INSERT OR REPLACE INTO books(id, account, key, json) VALUES (?1, ?2, ?3, ?4)",
            params![b.id, b.account, fold(&b.title), json(&b)],
        )?;
        Ok(())
    }

    /// One account's shows and their episodes after a sync.
    pub fn put_shows(
        &mut self,
        account: &str,
        shows: &[(PodcastShow, Vec<PodcastEpisode>)],
    ) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM shows WHERE account = ?1", [account])?;
        tx.execute("DELETE FROM episodes WHERE account = ?1", [account])?;
        {
            let mut s = tx.prepare(
                "INSERT OR REPLACE INTO shows(id, account, key, json) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut e = tx.prepare(
                "INSERT OR REPLACE INTO episodes(id, account, show_id, published, json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (show, eps) in shows {
                s.execute(params![show.id, account, fold(&show.title), json(show)])?;
                for x in eps {
                    let mut x = x.clone();
                    x.progress = None;
                    e.execute(params![
                        x.id,
                        account,
                        x.show_id,
                        x.published.map(|p| p as i64),
                        json(&x)
                    ])?;
                }
            }
        }
        tx.commit()
    }

    /// A show's detail (its episodes now), kept.
    pub fn keep_show(
        &mut self,
        show: &PodcastShow,
        eps: &[PodcastEpisode],
    ) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO shows(id, account, key, json) VALUES (?1, ?2, ?3, ?4)",
            params![show.id, show.account, fold(&show.title), json(show)],
        )?;
        tx.execute("DELETE FROM episodes WHERE show_id = ?1", [&show.id])?;
        for x in eps {
            let mut x = x.clone();
            x.progress = None;
            tx.execute(
                "INSERT OR REPLACE INTO episodes(id, account, show_id, published, json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    x.id,
                    x.account,
                    x.show_id,
                    x.published.map(|p| p as i64),
                    json(&x)
                ],
            )?;
        }
        tx.commit()
    }

    /// Of the provider's progress `list`, what is newer than the store's
    /// and says something else (another position, finished): stored, and
    /// returned. Items the store has no book or episode of stay out (a
    /// hidden library's).
    pub fn newer_progress(
        &mut self,
        list: &[(String, MediaProgress)],
    ) -> rusqlite::Result<Vec<(String, MediaProgress)>> {
        let mut out = Vec::new();
        for (id, p) in list {
            let known: Option<i64> = self
                .db
                .query_row(
                    "SELECT 1 FROM books WHERE id = ?1 UNION SELECT 1 FROM episodes WHERE id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            if known.is_none() {
                continue;
            }
            let had: Option<(f64, bool, i64)> = self
                .db
                .query_row(
                    "SELECT position, finished, updated FROM progress WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let changed = match had {
                None => true,
                Some((pos, fin, upd)) => {
                    p.updated > upd as u64 && ((p.position - pos).abs() >= 1.0 || p.finished != fin)
                }
            };
            if changed {
                self.set_progress(id, p)?;
                out.push((id.clone(), p.clone()));
            }
        }
        Ok(out)
    }

    /// One account's progress after a sync (the provider's).
    pub fn put_progress(
        &mut self,
        account: &str,
        list: &[(String, MediaProgress)],
    ) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM progress WHERE account = ?1", [account])?;
        for (id, p) in list {
            put_progress(&tx, account, id, p)?;
            // The provider says removed from continue listening (ABS).
            if p.hidden {
                listening::hide(&tx, account, id, p.updated)?;
            }
        }
        tx.commit()
    }

    /// One item's progress (played here, marked played): kept unless the
    /// stored one is newer.
    pub fn set_progress(&mut self, id: &str, p: &MediaProgress) -> rusqlite::Result<()> {
        let account = crate::source::ids::account_of(id).to_string();
        let newer: Option<i64> = self
            .db
            .query_row("SELECT updated FROM progress WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        if newer.is_some_and(|u| u as u64 > p.updated) {
            return Ok(());
        }
        put_progress(&self.db, &account, id, p)
    }

    /// How many books and shows are stored.
    pub fn spoken_count(&self) -> u32 {
        self.count("books") + self.count("shows")
    }
}

fn put_progress(
    db: &rusqlite::Connection,
    account: &str,
    id: &str,
    p: &MediaProgress,
) -> rusqlite::Result<()> {
    let media: Option<i64> = db
        .query_row("SELECT 1 FROM books WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    let media = if media.is_some() {
        "audiobook"
    } else {
        "podcast"
    };
    db.execute(
        "INSERT OR REPLACE INTO progress(id, account, media, position, duration, finished, updated)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            account,
            media,
            p.position,
            p.duration,
            p.finished,
            p.updated as i64
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
