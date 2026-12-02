//! Writes from this player: a star set here, a play scrobbled.

use rusqlite::params;

use super::Library;
use crate::source::StarKind;

impl Library {
    /// A star set here, in the store at once.
    pub fn star(&mut self, id: &str, kind: StarKind, on: bool, at_ms: u64) {
        let at = on.then_some(at_ms as i64);
        let r = match kind {
            StarKind::Track => self
                .db
                .execute(
                    "UPDATE tracks SET starred = ?2, starred_at = ?3 WHERE id = ?1",
                    params![id, on, at],
                )
                .and_then(|_| {
                    self.db.execute(
                        "UPDATE playlist_tracks SET starred = ?2 WHERE id = ?1",
                        params![id, on],
                    )
                }),
            StarKind::Album => self.db.execute(
                "UPDATE albums SET starred = ?2, starred_at = ?3 WHERE id = ?1",
                params![id, on, at],
            ),
            StarKind::Artist => self.db.execute(
                "UPDATE artists SET starred = ?2 WHERE id = ?1",
                params![id, on],
            ),
        };
        if let Err(e) = r {
            eprintln!("music: library store: {e}");
        }
    }

    /// A scrobble submitted: the album (and the track) was played now.
    pub fn played(&mut self, album_id: &str, track: Option<&str>, at_ms: u64) {
        let _ = self.db.execute(
            "UPDATE albums SET played = ?2, play_count = COALESCE(play_count, 0) + 1 WHERE id = ?1",
            params![album_id, at_ms as i64],
        );
        if let Some(t) = track {
            let _ = self.db.execute(
                "UPDATE tracks SET played = ?2, play_count = COALESCE(play_count, 0) + 1 WHERE id = ?1",
                params![t, at_ms as i64],
            );
        }
    }
}
