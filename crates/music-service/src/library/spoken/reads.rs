//! Reads of podcasts and audiobooks, with each item's progress attached:
//! books (sorted, filtered by author, series or text), a book, shows (with
//! their new episodes counted), a show and its episodes, the newest
//! episodes, what to continue, authors and series.

use std::collections::HashMap;

use rusqlite::OptionalExtension;
use spectra_music_core::model::{Audiobook, MediaProgress, PodcastEpisode, PodcastShow};

use super::super::Library;
use super::super::text::fold;

/// Which books: sorted by `sort` (`added` (default), `title`, `author`,
/// `recent`: last listened), only an author's, a series' (in series order)
/// or those matching `query`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookQuery {
    pub sort: Option<String>,
    pub author: Option<String>,
    pub series: Option<String>,
    pub query: Option<String>,
}

impl Library {
    pub(super) fn rows<T: serde::de::DeserializeOwned>(&self, sql: &str, p: &[&str]) -> Vec<T> {
        let Ok(mut st) = self.db.prepare(sql) else {
            return Vec::new();
        };
        let params = rusqlite::params_from_iter(p.iter());
        st.query_map(params, |r| r.get::<_, String>(0))
            .map(|it| {
                it.filter_map(Result::ok)
                    .filter_map(|j| serde_json::from_str(&j).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Every stored progress, by item id.
    pub(super) fn progress_map(&self) -> HashMap<String, MediaProgress> {
        let Ok(mut st) = self.db.prepare(
            "SELECT p.id, p.position, p.duration, p.finished, p.updated, h.at FROM progress p
                 LEFT JOIN continue_hidden h ON h.id = p.id",
        ) else {
            return HashMap::new();
        };
        st.query_map([], |r| {
            let updated: i64 = r.get(4)?;
            let hide: Option<i64> = r.get(5)?;
            Ok((
                r.get::<_, String>(0)?,
                MediaProgress {
                    position: r.get(1)?,
                    duration: r.get(2)?,
                    finished: r.get(3)?,
                    updated: updated as u64,
                    hidden: hide.is_some_and(|h| h >= updated),
                },
            ))
        })
        .map(|it| it.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn progress_of(&self, id: &str) -> Option<MediaProgress> {
        self.db
            .query_row(
                "SELECT p.position, p.duration, p.finished, p.updated, h.at FROM progress p
                 LEFT JOIN continue_hidden h ON h.id = p.id WHERE p.id = ?1",
                [id],
                |r| {
                    let updated: i64 = r.get(3)?;
                    let hide: Option<i64> = r.get(4)?;
                    Ok(MediaProgress {
                        position: r.get(0)?,
                        duration: r.get(1)?,
                        finished: r.get(2)?,
                        updated: updated as u64,
                        hidden: hide.is_some_and(|h| h >= updated),
                    })
                },
            )
            .optional()
            .ok()
            .flatten()
    }

    pub(super) fn all_books(&self) -> Vec<Audiobook> {
        let sql = format!("SELECT json FROM books WHERE 1{}", self.only_sql("account"));
        let mut v: Vec<Audiobook> = self.rows(&sql, &[]);
        v.retain(|b| {
            self.in_view(
                &b.account,
                b.library.as_deref(),
                b.library_name.as_deref(),
                b.explicit,
            )
        });
        let pm = self.progress_map();
        for b in &mut v {
            b.progress = pm.get(&b.id).cloned();
        }
        v
    }

    pub fn books(&self, q: &BookQuery, offset: u32, size: u32) -> Vec<Audiobook> {
        let mut v = self.all_books();
        if let Some(a) = &q.author {
            v.retain(|b| b.authors.iter().any(|x| x == a));
        }
        if let Some(s) = &q.series {
            v.retain(|b| b.series.as_deref() == Some(s.as_str()));
        }
        if let Some(t) = q.query.as_deref().map(fold).filter(|t| !t.is_empty()) {
            v.retain(|b| {
                let hay = fold(&format!(
                    "{} {} {} {}",
                    b.title,
                    b.authors.join(" "),
                    b.narrators.join(" "),
                    b.series.as_deref().unwrap_or("")
                ));
                hay.contains(&t)
            });
        }
        let updated = |b: &Audiobook| b.progress.as_ref().map_or(0, |p| p.updated);
        match q.sort.as_deref() {
            _ if q.series.is_some() => {
                let _ = self.order_series("", q.series.as_deref().unwrap_or(""), &mut v);
            }
            Some("title") => v.sort_by_cached_key(|b| fold(&b.title)),
            Some("author") => {
                v.sort_by_cached_key(|b| (fold(&b.authors.join(", ")), fold(&b.title)))
            }
            Some("recent") => v.sort_by_key(|b| std::cmp::Reverse(updated(b))),
            _ => v.sort_by_key(|b| std::cmp::Reverse(b.added.unwrap_or(0))),
        }
        v.into_iter()
            .skip(offset as usize)
            .take(size as usize)
            .collect()
    }

    pub fn book(&self, id: &str) -> Option<Audiobook> {
        let mut b: Audiobook = self
            .rows("SELECT json FROM books WHERE id = ?1", &[id])
            .pop()?;
        b.progress = self.progress_of(id);
        Some(b)
    }

    /// Authors (or series) and how many books each has, by name.
    pub fn book_groups(&self, series: bool) -> Vec<(String, u32)> {
        let mut m: HashMap<String, u32> = HashMap::new();
        for b in self.all_books() {
            let names = if series {
                b.series.into_iter().collect()
            } else {
                b.authors
            };
            for n in names {
                *m.entry(n).or_default() += 1;
            }
        }
        let mut v: Vec<(String, u32)> = m.into_iter().collect();
        v.sort_by_cached_key(|(n, _)| fold(n));
        v
    }

    /// `listed`: a list (the view's libraries only), not one show's or
    /// episode's own.
    pub(super) fn episodes_where(
        &self,
        sql_where: &str,
        p: &[&str],
        listed: bool,
    ) -> Vec<PodcastEpisode> {
        let sql = format!(
            "SELECT json FROM episodes WHERE {sql_where}{} ORDER BY published DESC",
            self.only_sql("account")
        );
        let mut v: Vec<PodcastEpisode> = self.rows(&sql, p);
        if listed {
            v.retain(|e| {
                self.in_view(
                    &e.account,
                    e.library.as_deref(),
                    e.library_name.as_deref(),
                    e.explicit,
                )
            });
        }
        let pm = self.progress_map();
        for e in &mut v {
            e.progress = pm.get(&e.id).cloned();
        }
        v
    }

    /// Shows whose every stored episode is explicit:
    /// hidden like an explicit show while the filter is on. Empty when on.
    pub(super) fn all_explicit_shows(&self) -> std::collections::HashSet<String> {
        if self.show_explicit {
            return Default::default();
        }
        let mut any: HashMap<String, bool> = HashMap::new();
        let all: Vec<PodcastEpisode> = self.rows("SELECT json FROM episodes", &[]);
        for e in all {
            *any.entry(e.show_id).or_default() |= !e.explicit;
        }
        any.into_iter()
            .filter(|(_, clean)| !clean)
            .map(|(id, _)| id)
            .collect()
    }

    pub fn shows(&self) -> Vec<PodcastShow> {
        let sql = format!(
            "SELECT json FROM shows WHERE 1{} ORDER BY key",
            self.only_sql("account")
        );
        let mut v: Vec<PodcastShow> = self.rows(&sql, &[]);
        let dirty = self.all_explicit_shows();
        v.retain(|s| {
            !dirty.contains(&s.id)
                && self.in_view(
                    &s.account,
                    s.library.as_deref(),
                    s.library_name.as_deref(),
                    s.explicit,
                )
        });
        let mut latest: HashMap<String, u64> = HashMap::new();
        let mut new: HashMap<String, u32> = HashMap::new();
        for e in self.episodes_where("1", &[], true) {
            if let Some(p) = e.published {
                let l = latest.entry(e.show_id.clone()).or_default();
                *l = (*l).max(p);
            }
            if e.progress.is_none() {
                *new.entry(e.show_id.clone()).or_default() += 1;
            }
        }
        for s in &mut v {
            s.new_episodes = new.get(&s.id).copied().unwrap_or(0);
            s.latest = latest.get(&s.id).copied();
        }
        v
    }

    pub fn show(&self, id: &str) -> Option<(PodcastShow, Vec<PodcastEpisode>)> {
        let mut s: PodcastShow = self
            .rows("SELECT json FROM shows WHERE id = ?1", &[id])
            .pop()?;
        let e = self.show_episodes(id);
        s.new_episodes = e.iter().filter(|e| e.progress.is_none()).count() as u32;
        s.order = Some(self.order_of(id).as_str().to_string());
        Some((s, e))
    }

    pub fn episode(&self, id: &str) -> Option<PodcastEpisode> {
        self.episodes_where("id = ?1", &[id], false).pop()
    }

    /// The newest episodes across shows.
    pub fn recent_episodes(&self, offset: u32, size: u32) -> Vec<PodcastEpisode> {
        self.episodes_where("1", &[], true)
            .into_iter()
            .skip(offset as usize)
            .take(size as usize)
            .collect()
    }
}
