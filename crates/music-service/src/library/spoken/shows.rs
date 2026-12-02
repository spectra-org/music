//! A sync's shows: only those whose change marker moved are fetched
//! again; the others keep their stored row and episodes; a show no longer
//! listed goes with its episodes.

use std::collections::HashSet;

use rusqlite::{OptionalExtension, params};
use spectra_music_core::model::{PodcastEpisode, PodcastShow};

use super::super::Library;
use super::super::text::fold;
use super::json;
use crate::source::SyncShow;

impl Library {
    /// The listed shows whose episodes must be fetched: new, changed,
    /// without a marker, or every one with `full`.
    pub fn shows_to_fetch(&self, listed: &[SyncShow], full: bool) -> rusqlite::Result<Vec<String>> {
        let mut stored = self.db.prepare(
            "SELECT m.marker FROM show_marks m JOIN shows s ON s.id = m.id WHERE m.id = ?1",
        )?;
        let mut out = Vec::new();
        for s in listed {
            let keep = match (&s.changed, full) {
                (Some(c), false) => stored
                    .query_row([&s.show.id], |r| r.get::<_, String>(0))
                    .optional()?
                    .is_some_and(|m| m == *c),
                _ => false,
            };
            if !keep {
                out.push(s.show.id.clone());
            }
        }
        Ok(out)
    }

    /// One account's shows after a sync: `fetched` (with their episodes)
    /// replace theirs and take the listing's marker; listed ones not
    /// fetched stay as stored; the rest go.
    pub fn put_synced_shows(
        &mut self,
        account: &str,
        listed: &[SyncShow],
        fetched: &[(PodcastShow, Vec<PodcastEpisode>)],
    ) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        let ids: HashSet<&str> = listed.iter().map(|s| s.show.id.as_str()).collect();
        let old: Vec<String> = {
            let mut s = tx.prepare("SELECT id FROM shows WHERE account = ?1")?;
            s.query_map([account], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        };
        for id in old.iter().filter(|i| !ids.contains(i.as_str())) {
            tx.execute("DELETE FROM shows WHERE id = ?1", [id])?;
            tx.execute("DELETE FROM episodes WHERE show_id = ?1", [id])?;
            tx.execute("DELETE FROM show_marks WHERE id = ?1", [id])?;
        }
        {
            let mut show = tx.prepare(
                "INSERT OR REPLACE INTO shows(id, account, key, json) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut drop = tx.prepare("DELETE FROM episodes WHERE show_id = ?1")?;
            let mut ep = tx.prepare(
                "INSERT OR REPLACE INTO episodes(id, account, show_id, published, json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            let mut mark = tx.prepare(
                "INSERT OR REPLACE INTO show_marks(id, account, marker) VALUES (?1, ?2, ?3)",
            )?;
            let mut unmark = tx.prepare("DELETE FROM show_marks WHERE id = ?1")?;
            for (s, eps) in fetched {
                show.execute(params![s.id, account, fold(&s.title), json(s)])?;
                drop.execute([&s.id])?;
                for x in eps {
                    let mut x = x.clone();
                    x.progress = None;
                    ep.execute(params![
                        x.id,
                        account,
                        x.show_id,
                        x.published.map(|p| p as i64),
                        json(&x)
                    ])?;
                }
                match listed
                    .iter()
                    .find(|l| l.show.id == s.id)
                    .and_then(|l| l.changed.as_ref())
                {
                    Some(m) => mark.execute(params![s.id, account, m])?,
                    None => unmark.execute([&s.id])?,
                };
            }
        }
        tx.commit()
    }

    /// Every stored episode id of an account.
    pub fn episode_ids(&self, account: &str) -> rusqlite::Result<Vec<String>> {
        let mut s = self
            .db
            .prepare("SELECT id FROM episodes WHERE account = ?1")?;
        s.query_map([account], |r| r.get(0))?.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(id: &str, marker: Option<&str>) -> SyncShow {
        SyncShow {
            show: PodcastShow {
                id: id.into(),
                account: "a".into(),
                title: format!("Show {id}"),
                ..Default::default()
            },
            changed: marker.map(str::to_string),
        }
    }

    fn episode(id: &str, show: &str) -> PodcastEpisode {
        PodcastEpisode {
            id: id.into(),
            account: "a".into(),
            show_id: show.into(),
            title: format!("Ep {id}"),
            ..Default::default()
        }
    }

    fn episodes_of(l: &Library, show: &str) -> u32 {
        l.db.query_row(
            "SELECT count(*) FROM episodes WHERE show_id = ?1",
            [show],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn only_changed_shows_are_fetched_again() {
        let mut l = Library::memory();
        let first = [
            listed("a:s1", Some("1|2")),
            listed("a:s2", Some("1|1")),
            listed("a:s3", None),
        ];
        assert_eq!(
            l.shows_to_fetch(&first, false).unwrap().len(),
            3,
            "nothing stored"
        );
        let fetched: Vec<_> = first
            .iter()
            .map(|s| {
                (
                    s.show.clone(),
                    vec![episode(&format!("{}:e", s.show.id), &s.show.id)],
                )
            })
            .collect();
        l.put_synced_shows("a", &first, &fetched).unwrap();
        // s1 unchanged, s2 got an episode, s3 has no marker, s4 is new.
        let next = [
            listed("a:s1", Some("1|2")),
            listed("a:s2", Some("5|2")),
            listed("a:s3", None),
            listed("a:s4", Some("1|0")),
        ];
        assert_eq!(
            l.shows_to_fetch(&next, false).unwrap(),
            ["a:s2", "a:s3", "a:s4"]
        );
        assert_eq!(l.shows_to_fetch(&next, true).unwrap().len(), 4, "full");
    }

    #[test]
    fn unchanged_shows_keep_their_episodes_and_gone_ones_go() {
        let mut l = Library::memory();
        let first = [listed("a:s1", Some("1")), listed("a:s2", Some("1"))];
        let fetched = vec![
            (
                first[0].show.clone(),
                vec![episode("a:e1", "a:s1"), episode("a:e2", "a:s1")],
            ),
            (first[1].show.clone(), vec![episode("a:e3", "a:s2")]),
        ];
        l.put_synced_shows("a", &first, &fetched).unwrap();
        // s2 left the server; s1 listed, not fetched.
        l.put_synced_shows("a", &first[..1], &[]).unwrap();
        assert_eq!(episodes_of(&l, "a:s1"), 2);
        assert_eq!(episodes_of(&l, "a:s2"), 0);
        assert!(l.shows_to_fetch(&first[..1], false).unwrap().is_empty());
        // A show whose row went (an older service rewrote the shows) is fetched.
        l.db.execute("DELETE FROM shows WHERE id = 'a:s1'", [])
            .unwrap();
        assert_eq!(l.shows_to_fetch(&first[..1], false).unwrap(), ["a:s1"]);
    }
}
