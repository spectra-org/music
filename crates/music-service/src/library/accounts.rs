//! Accounts in the store: rows of accounts no longer configured go;
//! what each holds and when it last synced.

use spectra_music_core::model::MusicAccountCounts;

use super::Library;

impl Library {
    /// Rows of accounts no longer configured go, so merged views
    /// show only what is there.
    pub fn keep_accounts(&mut self, accounts: &[String]) -> rusqlite::Result<()> {
        if accounts.is_empty() {
            return Ok(());
        }
        let list = accounts
            .iter()
            .map(|a| format!("'{}'", a.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(", ");
        let tx = self.db.transaction()?;
        tx.execute_batch(&format!(
            "DELETE FROM album_genres WHERE album_id IN
               (SELECT id FROM albums WHERE account NOT IN ({list}));
             DELETE FROM tracks WHERE account NOT IN ({list});
             DELETE FROM albums WHERE account NOT IN ({list});
             DELETE FROM artists WHERE account NOT IN ({list});
             DELETE FROM playlist_tracks WHERE playlist_id IN
               (SELECT id FROM playlists WHERE account NOT IN ({list}));
             DELETE FROM playlists WHERE account NOT IN ({list});
             DELETE FROM genres WHERE account NOT IN ({list});
             DELETE FROM shows WHERE account NOT IN ({list});
             DELETE FROM episodes WHERE account NOT IN ({list});
             DELETE FROM books WHERE account NOT IN ({list});
             DELETE FROM progress WHERE account NOT IN ({list});
             DELETE FROM continue_hidden WHERE account NOT IN ({list});
             DELETE FROM show_marks WHERE account NOT IN ({list});
             DELETE FROM book_authors WHERE account NOT IN ({list});
             DELETE FROM book_series WHERE account NOT IN ({list});
             DELETE FROM book_collections WHERE account NOT IN ({list});"
        ))?;
        tx.commit()
    }

    fn count_of(&self, table: &str, account: &str) -> u32 {
        self.db
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE account = ?1"),
                [account],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }

    /// What the store holds of one account (the accounts manager).
    pub fn account_counts(&self, account: &str) -> MusicAccountCounts {
        MusicAccountCounts {
            albums: self.count_of("albums", account),
            artists: self.count_of("artists", account),
            tracks: self.count_of("tracks", account),
            playlists: self.count_of("playlists", account),
            books: self.count_of("books", account),
            shows: self.count_of("shows", account),
            episodes: self.count_of("episodes", account),
        }
    }

    /// One account's last complete sync (unix ms).
    pub fn account_synced(&self, account: &str) -> Option<u64> {
        self.meta(&format!("synced_at:{account}"))
            .and_then(|s| s.parse().ok())
    }

    /// One account's last full sync (every album and show fetched), unix ms.
    pub fn account_full(&self, account: &str) -> Option<u64> {
        self.meta(&format!("full_at:{account}"))
            .and_then(|s| s.parse().ok())
    }

    pub fn set_account_full(&mut self, account: &str, at_ms: u64) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO meta(key, value) VALUES (?1, ?2)",
            [format!("full_at:{account}"), at_ms.to_string()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_sync_time_per_account() {
        let mut l = Library::memory();
        assert_eq!(l.account_counts("a"), MusicAccountCounts::default());
        assert_eq!(l.account_synced("a"), None);
        l.db.execute_batch(
            "INSERT INTO books(id, account, key, json) VALUES ('a:1', 'a', 'k', '{}'), ('b:1', 'b', 'k', '{}');
             INSERT INTO shows(id, account, key, json) VALUES ('a:s', 'a', 'k', '{}');",
        )
        .unwrap();
        l.finish_sync("a", 42, None).unwrap();
        let c = l.account_counts("a");
        assert_eq!((c.books, c.shows, c.albums), (1, 1, 0));
        assert_eq!(l.account_synced("a"), Some(42));
        assert_eq!(l.account_synced("b"), None);
    }
}
