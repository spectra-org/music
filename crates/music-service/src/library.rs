//! The local library: a SQLite file in the state dir
//! (`music/library.db`) holding artists, albums, tracks, playlists, stars,
//! play counts and dates, so lists answer without the network. SQLite, not
//! JSON: a 20k-album library has ~250k tracks; held in memory as JSON that
//! is ~100 MB and every change rewrites tens of MB, while SQLite keeps a few
//! MB of page cache, sorts and searches with indexes and writes each sync
//! step in one transaction.
//!
//! Item covers are server cover ids; the worker turns them into paths.
//! Tracks show their album's cover (one file per album, not per track).

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

mod accounts;
mod keep;
mod lists;
mod marks;
mod reads;
pub mod release;
mod rows;
mod schema;
mod similar;
pub mod spoken;
mod sync;
mod text;

pub use text::{fold, iso_ms};

/// What the library holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub albums: u32,
    pub artists: u32,
    pub tracks: u32,
    /// The last complete sync (unix ms).
    pub synced_at: Option<u64>,
    pub last_scan: Option<String>,
}

/// What a sync fetches after the catalog is in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Albums whose tracks are new or changed.
    pub albums: Vec<String>,
    pub playlists: Vec<String>,
}

pub struct Library {
    db: Connection,
    /// Lists answer only this account's rows (a view's `account`).
    only: Option<String>,
    /// Libraries kept apart (`separate_libraries`): (account, entry).
    separate: Vec<(String, String)>,
    /// Libraries hidden in the app: left out at once, before the next
    /// sync drops their rows: (account, entry).
    hidden: Vec<(String, String)>,
    /// Spoken lists answer only this library (a view's `library`).
    library: Option<String>,
    /// Explicit items are listed; off: left out of every list.
    show_explicit: bool,
    /// Each show's episode order.
    orders: spoken::Orders,
    /// Series orders set by hand: series key
    /// (its id, or `name:<name>`) to book ids.
    series_orders: std::collections::HashMap<String, Vec<String>>,
}

impl Library {
    /// Opens (or creates) the file; an unreadable or older one is replaced.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::open_for(path, None)
    }

    /// As `open`; an unscoped (schema 3) file is the `default` account's: its
    /// ids are scoped in place (a copy kept first as `library.db.pre086`;
    /// schema 4 to 5: `library.db.pre5`).
    pub fn open_for(path: &Path, default: Option<&str>) -> rusqlite::Result<Self> {
        if path.is_file() {
            match Self::version_of(path) {
                2 | 3 if default.is_some() => backup(path, ".pre086"),
                // Schema 5 (authors, series, collections).
                4 => backup(path, ".pre5"),
                _ => {}
            }
        }
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        match Self::open_inner(path, default) {
            Ok(l) => Ok(l),
            Err(e) => {
                eprintln!("music: library store unreadable ({e}); starting a new one");
                let _ = std::fs::remove_file(path);
                Self::open_inner(path, default)
            }
        }
    }

    fn open_inner(path: &Path, default: Option<&str>) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?, default)
    }

    pub fn memory() -> Self {
        Self::init(
            Connection::open_in_memory().expect("sqlite in memory"),
            None,
        )
        .expect("schema")
    }

    /// Lists answer only `account`'s rows; `None`: every account.
    pub fn set_only(&mut self, account: Option<String>) {
        self.only = account;
    }

    /// Libraries kept apart: (account, a library name or id) from the
    /// config. Their items leave the merged spoken lists.
    pub fn set_separate(&mut self, list: Vec<(String, String)>) {
        self.separate = list;
    }

    pub fn set_hidden(&mut self, list: Vec<(String, String)>) {
        self.hidden = list;
    }

    /// Spoken lists answer only `library`'s items; `None`: every library
    /// but the separate ones.
    pub fn set_library(&mut self, library: Option<String>) {
        self.library = library;
    }

    /// Explicit items listed; off: left out of every spoken list.
    pub fn set_show_explicit(&mut self, on: bool) {
        self.show_explicit = on;
    }

    /// Whether an item of `account` in library `id` (`name`) belongs in a
    /// spoken list now (an explicit one only while they are shown).
    pub(super) fn in_view(
        &self,
        account: &str,
        id: Option<&str>,
        name: Option<&str>,
        explicit: bool,
    ) -> bool {
        if explicit && !self.show_explicit {
            return false;
        }
        if self.is_hidden(account, id, name) {
            return false;
        }
        if let Some(l) = &self.library {
            return id == Some(l.as_str());
        }
        !self.is_separate(account, id, name)
    }

    /// A library hidden in the app: its items count and show nowhere.
    pub(super) fn is_hidden(&self, account: &str, id: Option<&str>, name: Option<&str>) -> bool {
        let Some(id) = id else {
            return false;
        };
        self.hidden.iter().any(|(a, e)| {
            a == account && spectra_music_core::config::names_library(e, id, name.unwrap_or(""))
        })
    }

    /// A separate library's item.
    pub(super) fn is_separate(&self, account: &str, id: Option<&str>, name: Option<&str>) -> bool {
        let Some(id) = id else {
            return false;
        };
        self.separate.iter().any(|(a, e)| {
            a == account && spectra_music_core::config::names_library(e, id, name.unwrap_or(""))
        })
    }

    /// ` AND <col> = '<account>'` while a view asks for one account (names
    /// are letters, digits, `.`, `_`, `-`: nothing to escape but quotes).
    pub(super) fn only_sql(&self, col: &str) -> String {
        match &self.only {
            Some(a) => format!(" AND {col} = '{}'", a.replace('\'', "''")),
            None => String::new(),
        }
    }

    /// The connection, for tables kept beside the library (lyrics).
    pub(crate) fn db(&self) -> &Connection {
        &self.db
    }

    fn meta(&self, key: &str) -> Option<String> {
        self.db
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    fn count(&self, table: &str) -> u32 {
        self.db
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap_or(0)
    }

    pub fn stats(&self) -> Stats {
        Stats {
            albums: self.count("albums"),
            artists: self.count("artists"),
            tracks: self.count("tracks"),
            synced_at: self.meta("synced_at").and_then(|s| s.parse().ok()),
            last_scan: self.meta("last_scan"),
        }
    }

    /// Nothing to answer from yet (never synced, no albums).
    pub fn is_empty(&self) -> bool {
        self.meta("synced_at").is_none() && self.count("albums") == 0
    }
}

#[cfg(test)]
mod tests;

/// A consistent copy of a store before an upgrade, once (`*.pre086`, `*.pre5`).
fn backup(path: &Path, suffix: &str) {
    let mut to = path.as_os_str().to_owned();
    to.push(suffix);
    let to = std::path::PathBuf::from(to);
    if to.exists() {
        return;
    }
    let r = Connection::open(path).and_then(|db| {
        db.execute("VACUUM INTO ?1", [to.display().to_string()])
            .map(drop)
    });
    if let Err(e) = r {
        eprintln!("music: library store: no backup before upgrading ({e})");
    }
}
