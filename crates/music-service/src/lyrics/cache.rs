//! Lyrics in the library store: one row per track, "none" too, so a
//! track is not asked about again for a while.

use rusqlite::{Connection, OptionalExtension, params};
use spectra_music_core::model::{MusicLyricLine, MusicLyrics};

/// Created beside the library's tables; a library schema change keeps it.
pub const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS lyrics(id TEXT PRIMARY KEY, source TEXT NOT NULL,
  synced INTEGER NOT NULL, lang TEXT, lines TEXT NOT NULL, others TEXT NOT NULL,
  online INTEGER NOT NULL, fetched_at INTEGER NOT NULL);
";

const DAY_MS: u64 = 86_400_000;
/// "None" is asked again after this.
pub const NONE_FOR: u64 = 7 * DAY_MS;
/// Found lyrics are fetched again after this (served while that fails).
pub const FOUND_FOR: u64 = 30 * DAY_MS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// `None`: no source had any.
    pub lyrics: Option<MusicLyrics>,
    /// The server's other entries (other languages), kept for later.
    pub others: Vec<MusicLyrics>,
    /// LRCLIB was asked too.
    pub online: bool,
    pub fetched_at: u64,
}

impl Entry {
    /// Good to serve without asking again; `online`: LRCLIB is on now (a
    /// "none" from before it was turned on is asked again).
    pub fn fresh(&self, now: u64, online: bool) -> bool {
        let age = now.saturating_sub(self.fetched_at);
        match self.lyrics {
            Some(_) => age < FOUND_FOR,
            None => age < NONE_FOR && (self.online || !online),
        }
    }
}

pub fn get(db: &Connection, id: &str) -> rusqlite::Result<Option<Entry>> {
    db.query_row(
        "SELECT source, synced, lang, lines, others, online, fetched_at FROM lyrics WHERE id = ?1",
        [id],
        |r| {
            let source: String = r.get(0)?;
            let lines: String = r.get(3)?;
            let others: String = r.get(4)?;
            let lyrics = (source != "none").then(|| MusicLyrics {
                synced: r.get(1).unwrap_or(false),
                source,
                lines: serde_json::from_str::<Vec<MusicLyricLine>>(&lines).unwrap_or_default(),
                lang: r.get(2).unwrap_or(None),
            });
            Ok(Entry {
                lyrics,
                others: serde_json::from_str(&others).unwrap_or_default(),
                online: r.get(5)?,
                fetched_at: r.get::<_, i64>(6)? as u64,
            })
        },
    )
    .optional()
}

pub fn put(db: &Connection, id: &str, e: &Entry) -> rusqlite::Result<()> {
    let none = MusicLyrics::default();
    let l = e.lyrics.as_ref().unwrap_or(&none);
    db.execute(
        "INSERT OR REPLACE INTO lyrics(id, source, synced, lang, lines, others, online, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            if e.lyrics.is_some() {
                l.source.as_str()
            } else {
                "none"
            },
            l.synced,
            l.lang,
            serde_json::to_string(&l.lines).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&e.others).unwrap_or_else(|_| "[]".into()),
            e.online,
            e.fetched_at as i64,
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;

    #[test]
    fn stored_and_fresh() {
        let lib = Library::memory();
        let db = lib.db();
        assert_eq!(get(db, "t1").unwrap(), None);
        let found = Entry {
            lyrics: Some(MusicLyrics {
                synced: true,
                source: "server".into(),
                lines: vec![MusicLyricLine {
                    start: Some(10),
                    text: "a".into(),
                }],
                lang: Some("eng".into()),
            }),
            others: vec![MusicLyrics::default()],
            online: false,
            fetched_at: 1000,
        };
        put(db, "t1", &found).unwrap();
        assert_eq!(get(db, "t1").unwrap().as_ref(), Some(&found));
        assert!(found.fresh(1000 + FOUND_FOR - 1, true));
        assert!(!found.fresh(1000 + FOUND_FOR, false));

        let none = Entry {
            lyrics: None,
            others: Vec::new(),
            online: false,
            fetched_at: 1000,
        };
        put(db, "t2", &none).unwrap();
        assert_eq!(get(db, "t2").unwrap().as_ref(), Some(&none));
        assert!(none.fresh(1000 + NONE_FOR - 1, false));
        assert!(
            !none.fresh(1000 + NONE_FOR, false),
            "none: asked again after 7 days"
        );
        assert!(
            !none.fresh(1001, true),
            "online turned on since: asked again"
        );
    }
}
