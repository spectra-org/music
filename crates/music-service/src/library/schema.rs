//! The store's tables: the schema, its version, and opening a file at it
//! (an older one upgraded in place or dropped and synced anew).
//!
//! Schema 4: every row belongs to an account. Ids are scoped
//! (`<account>:<id>`), so `account` is a generated column (the id's prefix,
//! indexed) on artists, albums, tracks and playlists; genres carry it as a
//! real column (a genre is a name, merged across accounts). Music rows say
//! `media = 'music'`; podcasts and audiobooks have their own tables.

use rusqlite::Connection;

use super::Library;

/// Bumped when the schema changes: an older file is dropped and synced anew
/// (unless an upgrade below takes it).
const SCHEMA: i64 = 5;
/// Schema 2 becomes 3 in place (albums.release, tracks by artist): no
/// new sync.
const UPGRADE_2_3: &str = "ALTER TABLE albums ADD COLUMN release TEXT;
 CREATE INDEX IF NOT EXISTS tracks_artist ON tracks(artist_id);";

/// The account of a scoped id, in SQL.
const ACCOUNT_OF_ID: &str = "substr(id, 1, instr(id, ':') - 1)";

fn schema_sql() -> String {
    let acc = format!("account TEXT GENERATED ALWAYS AS ({ACCOUNT_OF_ID}) VIRTUAL");
    format!(
        "
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE artists(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL,
  albums INTEGER NOT NULL, cover TEXT, starred INTEGER NOT NULL, {acc});
CREATE INDEX artists_key ON artists(key);
CREATE TABLE albums(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL,
  skey TEXT NOT NULL, artist TEXT NOT NULL, artist_id TEXT, year INTEGER,
  songs INTEGER NOT NULL, duration INTEGER NOT NULL, cover TEXT,
  starred INTEGER NOT NULL, starred_at INTEGER, play_count INTEGER,
  played INTEGER, created INTEGER, marker TEXT NOT NULL,
  tracks_ok INTEGER NOT NULL DEFAULT 0, seen INTEGER NOT NULL DEFAULT 1, release TEXT,
  media TEXT NOT NULL DEFAULT 'music', discs TEXT, {acc});
CREATE INDEX albums_key ON albums(key);
CREATE INDEX albums_artist ON albums(artist_id);
CREATE INDEX albums_created ON albums(created);
CREATE INDEX albums_played ON albums(played);
CREATE TABLE tracks(id TEXT PRIMARY KEY, album_id TEXT, pos INTEGER NOT NULL,
  title TEXT NOT NULL, artist TEXT NOT NULL, artist_id TEXT, album TEXT NOT NULL,
  track INTEGER, disc INTEGER, year INTEGER, duration INTEGER NOT NULL,
  cover TEXT, starred INTEGER NOT NULL, skey TEXT NOT NULL, created INTEGER,
  played INTEGER, play_count INTEGER, starred_at INTEGER,
  media TEXT NOT NULL DEFAULT 'music', {acc});
CREATE INDEX tracks_album ON tracks(album_id);
CREATE INDEX tracks_skey ON tracks(skey);
CREATE INDEX tracks_created ON tracks(created);
CREATE INDEX tracks_played ON tracks(played);
CREATE INDEX tracks_artist ON tracks(artist_id);
CREATE TABLE album_genres(album_id TEXT NOT NULL, genre TEXT NOT NULL,
  PRIMARY KEY(genre, album_id));
CREATE TABLE genres(account TEXT NOT NULL, name TEXT NOT NULL, key TEXT NOT NULL,
  albums INTEGER NOT NULL, songs INTEGER NOT NULL, PRIMARY KEY(account, name));
CREATE TABLE playlists(id TEXT PRIMARY KEY, name TEXT NOT NULL, key TEXT NOT NULL,
  songs INTEGER NOT NULL, duration INTEGER NOT NULL, cover TEXT, owner TEXT,
  changed TEXT, tracks_ok INTEGER NOT NULL DEFAULT 0, {acc});
CREATE TABLE playlist_tracks(playlist_id TEXT NOT NULL, pos INTEGER NOT NULL,
  id TEXT NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL, artist_id TEXT,
  album TEXT NOT NULL, album_id TEXT, track INTEGER, disc INTEGER, year INTEGER,
  duration INTEGER NOT NULL, cover TEXT, starred INTEGER NOT NULL,
  PRIMARY KEY(playlist_id, pos));
{ACCOUNT_INDEXES}
{SPOKEN_SQL}"
    )
}

const ACCOUNT_INDEXES: &str = "
CREATE INDEX IF NOT EXISTS artists_account ON artists(account);
CREATE INDEX IF NOT EXISTS albums_account ON albums(account);
CREATE INDEX IF NOT EXISTS tracks_account ON tracks(account);
CREATE INDEX IF NOT EXISTS playlists_account ON playlists(account);";

/// Podcasts and audiobooks. `json` holds the item as the model has it.
const SPOKEN_SQL: &str = "
CREATE TABLE IF NOT EXISTS shows(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  key TEXT NOT NULL, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS episodes(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  show_id TEXT NOT NULL, published INTEGER, json TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS episodes_show ON episodes(show_id);
CREATE TABLE IF NOT EXISTS books(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  key TEXT NOT NULL, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS progress(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  media TEXT NOT NULL, position REAL NOT NULL, duration REAL NOT NULL,
  finished INTEGER NOT NULL, updated INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS book_authors(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  key TEXT NOT NULL, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS book_series(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  key TEXT NOT NULL, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS book_collections(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  key TEXT NOT NULL, json TEXT NOT NULL);
";

/// Removed from "continue listening": an item (a book, an
/// episode) or a show, hidden while its progress is not newer than `at`
/// (unix ms). Show change markers of the last sync that fetched each
/// show (a marker counts only while its show is stored). Created in place
/// on any schema-5 file, without a version bump: an older service opens
/// the file as before and ignores them.
const CONTINUE_SQL: &str = "
CREATE TABLE IF NOT EXISTS continue_hidden(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS show_marks(id TEXT PRIMARY KEY, account TEXT NOT NULL,
  marker TEXT NOT NULL);";

/// Schema 4 to 5 in place (authors, series, collections):
/// the new tables, and the next start syncs at once (the stored sync time
/// set back) so they fill.
const UPGRADE_4_5: &str = "UPDATE meta SET value = '0' WHERE key = 'synced_at';";

/// Schema 3 to 4 in place: every id scoped by the one account that
/// held the whole library then (`a`, a valid account name: no quoting
/// needed beyond SQL's own). The lyrics cache follows.
fn upgrade_3_4(a: &str) -> String {
    let a = a.replace('\'', "''");
    let p =
        |col: &str| format!("{col} = CASE WHEN {col} IS NULL THEN NULL ELSE '{a}:' || {col} END");
    let acc = format!("account TEXT GENERATED ALWAYS AS ({ACCOUNT_OF_ID}) VIRTUAL");
    format!(
        "
UPDATE artists SET {id}, {cover};
UPDATE albums SET {id}, {artist_id}, {cover};
UPDATE tracks SET {id}, {album_id}, {artist_id}, {cover};
UPDATE playlists SET {id}, {cover};
UPDATE playlist_tracks SET {playlist_id}, {id}, {artist_id}, {album_id}, {cover};
UPDATE album_genres SET {album_id};
UPDATE lyrics SET {id};
ALTER TABLE artists ADD COLUMN {acc};
ALTER TABLE albums ADD COLUMN media TEXT NOT NULL DEFAULT 'music';
ALTER TABLE albums ADD COLUMN {acc};
ALTER TABLE tracks ADD COLUMN media TEXT NOT NULL DEFAULT 'music';
ALTER TABLE tracks ADD COLUMN {acc};
ALTER TABLE playlists ADD COLUMN {acc};
CREATE TABLE genres4(account TEXT NOT NULL, name TEXT NOT NULL, key TEXT NOT NULL,
  albums INTEGER NOT NULL, songs INTEGER NOT NULL, PRIMARY KEY(account, name));
INSERT INTO genres4 SELECT '{a}', name, key, albums, songs FROM genres;
DROP TABLE genres;
ALTER TABLE genres4 RENAME TO genres;
INSERT OR IGNORE INTO meta(key, value)
  SELECT 'synced_at:{a}', value FROM meta WHERE key = 'synced_at';
INSERT OR IGNORE INTO meta(key, value)
  SELECT 'last_scan:{a}', value FROM meta WHERE key = 'last_scan';
{ACCOUNT_INDEXES}
{SPOKEN_SQL}",
        id = p("id"),
        cover = p("cover"),
        artist_id = p("artist_id"),
        album_id = p("album_id"),
        playlist_id = p("playlist_id"),
    )
}

impl Library {
    /// `default`: the account an older (schema 3) file belongs to; without
    /// one an older file is dropped.
    pub(super) fn init(db: Connection, default: Option<&str>) -> rusqlite::Result<Self> {
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        let mut v: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if v == 2 {
            db.execute_batch(UPGRADE_2_3)?;
            db.pragma_update(None, "user_version", 3)?;
            v = 3;
        }
        // The lyrics cache is upgraded with the rest (its ids are scoped too).
        db.execute_batch(crate::lyrics::cache::SCHEMA_SQL)?;
        match (v, default) {
            (SCHEMA, _) => {}
            (4, _) => {
                let tx = db.unchecked_transaction()?;
                tx.execute_batch(SPOKEN_SQL)?;
                tx.execute_batch(UPGRADE_4_5)?;
                tx.pragma_update(None, "user_version", SCHEMA)?;
                tx.commit()?;
                eprintln!("music: library store: authors, series and collections added (schema 5)");
            }
            (3, Some(a)) => {
                let tx = db.unchecked_transaction()?;
                tx.execute_batch(&upgrade_3_4(a))?;
                tx.pragma_update(None, "user_version", SCHEMA)?;
                tx.commit()?;
                eprintln!("music: library store: ids scoped by account (086)");
            }
            _ => {
                db.execute_batch(
                    "DROP TABLE IF EXISTS meta; DROP TABLE IF EXISTS artists; DROP TABLE IF EXISTS albums;
                     DROP TABLE IF EXISTS tracks; DROP TABLE IF EXISTS playlists;
                     DROP TABLE IF EXISTS playlist_tracks;
                     DROP TABLE IF EXISTS album_genres; DROP TABLE IF EXISTS genres;
                     DROP TABLE IF EXISTS shows; DROP TABLE IF EXISTS episodes;
                     DROP TABLE IF EXISTS books; DROP TABLE IF EXISTS progress;
                     DROP TABLE IF EXISTS book_authors; DROP TABLE IF EXISTS book_series;
                     DROP TABLE IF EXISTS book_collections;
                     DROP TABLE IF EXISTS continue_hidden;
                     DELETE FROM lyrics;",
                )?;
                db.execute_batch(&schema_sql())?;
                db.pragma_update(None, "user_version", SCHEMA)?;
            }
        }
        db.execute_batch(CONTINUE_SQL)?;
        add_discs(&db)?;
        Ok(Self {
            db,
            only: None,
            separate: Vec::new(),
            hidden: Vec::new(),
            library: None,
            show_explicit: false,
            orders: Default::default(),
            series_orders: Default::default(),
        })
    }

    /// The schema version of a file (0 when new or unreadable).
    pub fn version_of(path: &std::path::Path) -> i64 {
        Connection::open(path)
            .and_then(|db| db.pragma_query_value(None, "user_version", |r| r.get(0)))
            .unwrap_or(0)
    }
}

/// Disc subtitles: a JSON list per album, added in place on
/// any file without a version bump (an older service reads columns by name
/// and leaves it alone). Filled when an album's tracks are fetched next.
fn add_discs(db: &Connection) -> rusqlite::Result<()> {
    let has: bool = db.query_row(
        "SELECT COUNT(*) > 0 FROM pragma_table_info('albums') WHERE name = 'discs'",
        [],
        |r| r.get(0),
    )?;
    if !has {
        db.execute_batch("ALTER TABLE albums ADD COLUMN discs TEXT;")?;
    }
    Ok(())
}
