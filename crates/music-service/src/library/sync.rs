//! Writes of a sync: the catalog (albums, artists, playlists, genres),
//! album and playlist tracks, stars, and the sync's end.

use std::collections::HashSet;

use rusqlite::{OptionalExtension, params};

use super::rows::discs_json;
use super::text::{fold, search_key};
use super::{Library, Plan};
use crate::source::{Album, Artist, Playlist, SyncAlbum, SyncPlaylist, SyncTrack, Track};

fn marker(a: &SyncAlbum) -> String {
    let m = &a.album.item;
    // Plays too: an album played elsewhere is fetched again, so its
    // tracks' play counts and dates follow.
    format!(
        "{}|{}|{}|{}|{}|{:?}|{}|{:?}|{:?}",
        a.album.cover.as_deref().unwrap_or(""),
        m.songs,
        m.duration,
        m.name,
        m.artist,
        m.year,
        a.changed.as_deref().unwrap_or(""),
        m.play_count,
        a.played
    )
}

impl Library {
    /// One account's albums, artists and playlists of a sync in (the
    /// other accounts' rows stay); what is gone goes (with its tracks). Returns the albums and playlists whose tracks must be
    /// fetched: new, changed, never fetched, or all with `full`.
    pub fn apply_catalog(
        &mut self,
        account: &str,
        albums: &[SyncAlbum],
        artists: &[Artist],
        playlists: &[SyncPlaylist],
        full: bool,
    ) -> rusqlite::Result<Plan> {
        let tx = self.db.transaction()?;
        let mut plan = Plan::default();
        tx.execute("UPDATE albums SET seen = 0 WHERE account = ?1", [account])?;
        {
            let mut old = tx.prepare("SELECT marker, tracks_ok FROM albums WHERE id = ?1")?;
            let mut put = tx.prepare(
                "INSERT INTO albums(id, name, key, skey, artist, artist_id, year, songs, duration,
                   cover, starred, starred_at, play_count, played, created, marker, tracks_ok, seen,
                   release)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 1,
                   ?18)
                 ON CONFLICT(id) DO UPDATE SET name = ?2, key = ?3, skey = ?4, artist = ?5,
                   artist_id = ?6, year = ?7, songs = ?8, duration = ?9, cover = ?10,
                   starred = ?11, starred_at = ?12, play_count = ?13, played = ?14,
                   created = ?15, marker = ?16, tracks_ok = ?17, seen = 1, release = ?18",
            )?;
            for a in albums {
                let m = &a.album.item;
                let mk = marker(a);
                let was: Option<(String, bool)> = old
                    .query_row([&m.id], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                let keep = !full && matches!(&was, Some((o, true)) if *o == mk);
                if !keep {
                    plan.albums.push(m.id.clone());
                }
                put.execute(params![
                    m.id,
                    m.name,
                    fold(&m.name),
                    search_key(&[&m.name, &m.artist]),
                    m.artist,
                    m.artist_id,
                    m.year,
                    m.songs,
                    m.duration,
                    a.album.cover,
                    m.starred,
                    a.starred_at,
                    m.play_count.map(|c| c as i64),
                    a.played,
                    a.created,
                    mk,
                    keep,
                    m.release,
                ])?;
            }
        }
        tx.execute(
            "DELETE FROM album_genres WHERE album_id IN (SELECT id FROM albums WHERE account = ?1)",
            [account],
        )?;
        {
            let mut put =
                tx.prepare("INSERT OR IGNORE INTO album_genres(album_id, genre) VALUES (?1, ?2)")?;
            for a in albums {
                for g in &a.genres {
                    put.execute(params![a.album.item.id, g])?;
                }
            }
        }
        tx.execute(
            "DELETE FROM tracks WHERE album_id IN (SELECT id FROM albums WHERE seen = 0)",
            [],
        )?;
        tx.execute("DELETE FROM albums WHERE seen = 0", [])?;
        tx.execute("DELETE FROM artists WHERE account = ?1", [account])?;
        {
            let mut put = tx.prepare(
                "INSERT OR REPLACE INTO artists(id, name, key, albums, cover, starred)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for a in artists {
                let m = &a.item;
                put.execute(params![
                    m.id,
                    m.name,
                    fold(&m.name),
                    m.albums,
                    a.cover,
                    m.starred
                ])?;
            }
        }
        let keep_ids: HashSet<&str> = playlists
            .iter()
            .map(|p| p.playlist.item.id.as_str())
            .collect();
        let old_ids: Vec<String> = {
            let mut s = tx.prepare("SELECT id FROM playlists WHERE account = ?1")?;
            s.query_map([account], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        for id in old_ids.iter().filter(|i| !keep_ids.contains(i.as_str())) {
            tx.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
            tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
        }
        {
            let mut old = tx.prepare("SELECT changed, tracks_ok FROM playlists WHERE id = ?1")?;
            let mut put = tx.prepare(
                "INSERT INTO playlists(id, name, key, songs, duration, cover, owner, changed, tracks_ok)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET name = ?2, key = ?3, songs = ?4, duration = ?5,
                   cover = ?6, owner = ?7, changed = ?8, tracks_ok = ?9",
            )?;
            for p in playlists {
                let m = &p.playlist.item;
                let was: Option<(Option<String>, bool)> = old
                    .query_row([&m.id], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                // Without a change marker a playlist is fetched every sync.
                let keep = !full
                    && p.changed.is_some()
                    && matches!(&was, Some((c, true)) if *c == p.changed);
                if !keep {
                    plan.playlists.push(m.id.clone());
                }
                put.execute(params![
                    m.id,
                    m.name,
                    fold(&m.name),
                    m.songs,
                    m.duration,
                    p.playlist.cover,
                    m.owner,
                    p.changed,
                    keep
                ])?;
            }
        }
        tx.commit()?;
        Ok(plan)
    }

    /// An album's tracks (from `getAlbum`), replacing what was stored.
    pub fn put_album(&mut self, head: &Album, tracks: &[SyncTrack]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        Self::write_album(&tx, head, tracks)?;
        tx.commit()
    }

    /// Many albums' tracks in one transaction (a sync's batch).
    pub fn put_albums(&mut self, albums: &[(Album, Vec<SyncTrack>)]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        for (head, tracks) in albums {
            Self::write_album(&tx, head, tracks)?;
        }
        tx.commit()
    }

    fn write_album(
        tx: &rusqlite::Transaction,
        head: &Album,
        tracks: &[SyncTrack],
    ) -> rusqlite::Result<()> {
        let id = &head.item.id;
        tx.prepare_cached("DELETE FROM tracks WHERE album_id = ?1")?
            .execute([id])?;
        {
            let mut put = tx.prepare_cached(
                "INSERT OR REPLACE INTO tracks(id, album_id, pos, title, artist, artist_id, album,
                   track, disc, year, duration, cover, starred, skey, created, played,
                   play_count, starred_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                   ?17, ?18)",
            )?;
            for (i, s) in tracks.iter().enumerate() {
                let t = &s.track;
                let m = &t.item;
                put.execute(params![
                    m.id,
                    m.album_id.as_deref().unwrap_or(id),
                    i as i64,
                    m.title,
                    m.artist,
                    m.artist_id,
                    m.album,
                    m.track,
                    m.disc,
                    m.year,
                    m.duration,
                    t.cover,
                    m.starred,
                    search_key(&[&m.title, &m.artist, &m.album]),
                    s.created,
                    s.played,
                    s.play_count.map(|c| c as i64),
                    s.starred_at,
                ])?;
            }
        }
        tx.prepare_cached(
            "UPDATE albums SET tracks_ok = 1, songs = ?2, duration = ?3, discs = ?4 WHERE id = ?1",
        )?
        .execute(params![
            id,
            head.item.songs,
            head.item.duration,
            discs_json(&head.item.discs)
        ])?;
        Ok(())
    }

    pub fn put_playlist(&mut self, head: &Playlist, tracks: &[Track]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        let id = &head.item.id;
        tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
        {
            let mut put = tx.prepare(
                "INSERT INTO playlist_tracks(playlist_id, pos, id, title, artist, artist_id, album,
                   album_id, track, disc, year, duration, cover, starred)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            )?;
            for (i, t) in tracks.iter().enumerate() {
                let m = &t.item;
                put.execute(params![
                    id,
                    i as i64,
                    m.id,
                    m.title,
                    m.artist,
                    m.artist_id,
                    m.album,
                    m.album_id,
                    m.track,
                    m.disc,
                    m.year,
                    m.duration,
                    t.cover,
                    m.starred
                ])?;
            }
        }
        tx.execute(
            "UPDATE playlists SET tracks_ok = 1 WHERE id = ?1",
            params![id],
        )?;
        tx.commit()
    }

    /// An account's starred tracks (`getStarred2`): its other tracks are not.
    pub fn set_starred_tracks(&mut self, account: &str, ids: &[String]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "UPDATE tracks SET starred = 0 WHERE starred = 1 AND account = ?1",
            [account],
        )?;
        tx.execute(
            "UPDATE playlist_tracks SET starred = 0
             WHERE starred = 1 AND substr(id, 1, length(?1) + 1) = ?1 || ':'",
            [account],
        )?;
        for id in ids {
            tx.execute("UPDATE tracks SET starred = 1 WHERE id = ?1", [id])?;
            tx.execute("UPDATE playlist_tracks SET starred = 1 WHERE id = ?1", [id])?;
        }
        tx.commit()
    }

    /// An account's sync is complete (`synced_at:<account>`), and the
    /// store's (`synced_at`: the last account to finish).
    pub fn finish_sync(
        &mut self,
        account: &str,
        at_ms: u64,
        last_scan: Option<&str>,
    ) -> rusqlite::Result<()> {
        for key in ["synced_at".to_string(), format!("synced_at:{account}")] {
            self.db.execute(
                "INSERT OR REPLACE INTO meta(key, value) VALUES (?1, ?2)",
                [key, at_ms.to_string()],
            )?;
        }
        if let Some(s) = last_scan {
            for key in ["last_scan".to_string(), format!("last_scan:{account}")] {
                self.db.execute(
                    "INSERT OR REPLACE INTO meta(key, value) VALUES (?1, ?2)",
                    [key, s.to_string()],
                )?;
            }
        }
        Ok(())
    }
}
