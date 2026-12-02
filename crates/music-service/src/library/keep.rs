//! What the server answered for an album, playlist or artist the store did
//! not hold yet (added since the last sync), kept so the next look at it
//! needs no server. The rows carry an empty change marker, so the
//! next sync fetches them properly.

use rusqlite::params;

use super::Library;
use super::text::{fold, search_key};
use crate::source::{Album, Artist, Playlist, SyncTrack, Track};

impl Library {
    fn keep_album_row(tx: &rusqlite::Transaction, a: &Album) -> rusqlite::Result<()> {
        let m = &a.item;
        tx.execute(
            "INSERT OR IGNORE INTO albums(id, name, key, skey, artist, artist_id, year, songs,
               duration, cover, starred, starred_at, play_count, played, created, marker,
               tracks_ok, seen, release)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL, ?12, NULL, NULL, '', 0, 1,
               ?13)",
            params![
                m.id,
                m.name,
                fold(&m.name),
                search_key(&[&m.name, &m.artist]),
                m.artist,
                m.artist_id,
                m.year,
                m.songs,
                m.duration,
                a.cover,
                m.starred,
                m.play_count.map(|c| c as i64),
                m.release,
            ],
        )?;
        Ok(())
    }

    /// An album and its tracks from the server.
    pub fn keep_album(&mut self, head: &Album, tracks: &[Track]) -> rusqlite::Result<()> {
        {
            let tx = self.db.transaction()?;
            Self::keep_album_row(&tx, head)?;
            tx.commit()?;
        }
        let t: Vec<SyncTrack> = tracks.iter().cloned().map(SyncTrack::plain).collect();
        self.put_album(head, &t)
    }

    /// A playlist and its entries from the server.
    pub fn keep_playlist(&mut self, head: &Playlist, tracks: &[Track]) -> rusqlite::Result<()> {
        let m = &head.item;
        self.db.execute(
            "INSERT OR IGNORE INTO playlists(id, name, key, songs, duration, cover, owner,
               changed, tracks_ok)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, 0)",
            params![
                m.id,
                m.name,
                fold(&m.name),
                m.songs,
                m.duration,
                head.cover,
                m.owner
            ],
        )?;
        self.put_playlist(head, tracks)
    }

    /// An artist and its albums (their tracks come with the next sync or
    /// the first look at each).
    pub fn keep_artist(&mut self, head: &Artist, albums: &[Album]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        let m = &head.item;
        tx.execute(
            "INSERT OR IGNORE INTO artists(id, name, key, albums, cover, starred)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![m.id, m.name, fold(&m.name), m.albums, head.cover, m.starred],
        )?;
        for a in albums {
            Self::keep_album_row(&tx, a)?;
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use spectra_music_core::model::{MusicAlbum, MusicArtist, MusicPlaylist, MusicTrack};

    use super::*;
    use crate::source::Covered;

    fn album(id: &str) -> Album {
        Covered::new(
            MusicAlbum {
                id: id.into(),
                name: "New".into(),
                artist_id: Some("ar9".into()),
                ..Default::default()
            },
            Some(format!("al-{id}")),
        )
    }

    fn track(id: &str, album: &str) -> Track {
        Covered::new(
            MusicTrack {
                id: id.into(),
                album_id: Some(album.into()),
                ..Default::default()
            },
            None,
        )
    }

    #[test]
    fn kept_answers_are_read_back() {
        let mut l = Library::memory();
        l.keep_album(&album("n1"), &[track("t1", "n1")]).unwrap();
        let (head, tracks) = l.album("n1").unwrap();
        assert_eq!((head.item.name.as_str(), tracks.len()), ("New", 1));
        let p = Covered::new(
            MusicPlaylist {
                id: "p9".into(),
                name: "Later".into(),
                ..Default::default()
            },
            None,
        );
        l.keep_playlist(&p, &[track("t1", "n1")]).unwrap();
        assert_eq!(l.playlist("p9").unwrap().1.len(), 1);
        let ar = Covered::new(
            MusicArtist {
                id: "ar9".into(),
                name: "Nine".into(),
                ..Default::default()
            },
            None,
        );
        l.keep_artist(&ar, &[album("n1"), album("n2")]).unwrap();
        let (_, albums) = l.artist("ar9").unwrap();
        assert_eq!(albums.len(), 2);
        assert!(l.album("n2").is_none(), "its tracks are not known yet");
        // The next sync's catalog replaces them (marker "": fetched).
        let plan = l
            .apply_catalog(
                "",
                &[crate::source::SyncAlbum::plain(album("n1"))],
                &[],
                &[],
                false,
            )
            .unwrap();
        assert_eq!(plan.albums, ["n1"]);
    }
}
