//! Where you are in podcasts and books:
//! each show's episode order (oldest or newest first, per show), "continue
//! listening" (books in progress; podcasts one entry per show: the episode
//! in progress, else the next one after the last finished), the episode
//! that comes after another, and items or shows removed from continue
//! listening (`continue_hidden`: hidden while their progress is not newer
//! than the hide).

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};
use spectra_music_core::config::PodcastOrder;
use spectra_music_core::model::{Audiobook, MediaProgress, PodcastEpisode};

use super::super::Library;

/// The config's order and each show's own (`music/podcasts.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Orders {
    pub default: PodcastOrder,
    pub shows: HashMap<String, PodcastOrder>,
}

impl Orders {
    pub fn of(&self, show: &str) -> PodcastOrder {
        self.shows.get(show).copied().unwrap_or(self.default)
    }
}

/// `eps` (newest first) in `order`.
pub fn in_order(mut eps: Vec<PodcastEpisode>, order: PodcastOrder) -> Vec<PodcastEpisode> {
    if order == PodcastOrder::Oldest {
        eps.reverse();
    }
    eps
}

fn finished(e: &PodcastEpisode) -> bool {
    e.progress.as_ref().is_some_and(|p| p.finished)
}

fn updated(e: &PodcastEpisode) -> u64 {
    e.progress.as_ref().map_or(0, |p| p.updated)
}

/// What to continue in a show (`eps` in its order): the episode in
/// progress (the last listened), else the first unfinished one after the
/// last finished. `None`: never started, or through.
pub fn next_up(eps: &[PodcastEpisode]) -> Option<&PodcastEpisode> {
    let started = eps
        .iter()
        .filter(|e| e.progress.as_ref().is_some_and(MediaProgress::in_progress))
        .max_by_key(|e| updated(e));
    if started.is_some() {
        return started;
    }
    let last = eps.iter().rposition(finished)?;
    eps[last + 1..].iter().find(|e| !finished(e))
}

/// The episode after `id` in its show's order that is not finished.
pub fn after<'a>(eps: &'a [PodcastEpisode], id: &str) -> Option<&'a PodcastEpisode> {
    let i = eps.iter().position(|e| e.id == id)?;
    eps[i + 1..].iter().find(|e| !finished(e))
}

impl Library {
    pub fn set_orders(&mut self, o: Orders) {
        self.orders = o;
    }

    pub fn order_of(&self, show: &str) -> PodcastOrder {
        self.orders.of(show)
    }

    /// When `id` (an item or a show) was removed from continue listening.
    pub(super) fn hidden_at(&self) -> HashMap<String, u64> {
        let Ok(mut st) = self.db.prepare("SELECT id, at FROM continue_hidden") else {
            return HashMap::new();
        };
        st.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))
        })
        .map(|it| it.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    /// `id` (a book, an episode or a show) leaves continue listening until
    /// its progress is newer than `at`.
    pub fn hide_continue(&mut self, id: &str, at: u64) -> rusqlite::Result<()> {
        let account = crate::source::ids::account_of(id).to_string();
        hide(&self.db, &account, id, at)
    }

    /// `id` back to not started: its progress and any hide go.
    pub fn reset_progress(&mut self, id: &str) -> rusqlite::Result<()> {
        self.db
            .execute("DELETE FROM progress WHERE id = ?1", [id])?;
        self.db
            .execute("DELETE FROM continue_hidden WHERE id = ?1", [id])?;
        Ok(())
    }

    /// A show's episodes in its order (every stored one, the filter aside).
    pub fn show_episodes(&self, show: &str) -> Vec<PodcastEpisode> {
        let mut v = self.episodes_where("show_id = ?1", &[show], false);
        v.retain(|x| self.show_explicit || !x.explicit);
        in_order(v, self.order_of(show))
    }

    /// What Play on a show plays: the episode to continue, else the first
    /// unfinished one in the show's order.
    pub fn show_target(&self, show: &str) -> Option<PodcastEpisode> {
        let eps = self.show_episodes(show);
        next_up(&eps)
            .or_else(|| eps.iter().find(|e| !finished(e)))
            .cloned()
    }

    /// The episode to play after `id` (its show's next unfinished one).
    pub fn episode_after(&self, id: &str) -> Option<PodcastEpisode> {
        let e = self.episode(id)?;
        after(&self.show_episodes(&e.show_id), id).cloned()
    }

    /// Books in progress and not removed, last listened first.
    pub fn continue_books(&self, size: u32) -> Vec<Audiobook> {
        let mut v: Vec<Audiobook> = self
            .all_books()
            .into_iter()
            .filter(|b| {
                b.progress
                    .as_ref()
                    .is_some_and(|p| p.in_progress() && !p.hidden)
            })
            .collect();
        v.sort_by_key(|b| std::cmp::Reverse(b.progress.as_ref().map_or(0, |p| p.updated)));
        v.truncate(size as usize);
        v
    }

    /// One entry per show listened to: its episode in progress, else the
    /// next after the last finished (in the show's order); shows last
    /// listened first. A show removed stays out until something in it is
    /// listened to after that.
    pub fn continue_episodes(&self, size: u32) -> Vec<PodcastEpisode> {
        let mut by_show: HashMap<String, Vec<PodcastEpisode>> = HashMap::new();
        for e in self.episodes_where("1", &[], true) {
            by_show.entry(e.show_id.clone()).or_default().push(e);
        }
        let hidden = self.hidden_at();
        let mut out: Vec<(u64, PodcastEpisode)> = Vec::new();
        for (show, eps) in by_show {
            let Some(last) = eps.iter().max_by_key(|e| updated(e)) else {
                continue;
            };
            let at = updated(last);
            let gone = last.progress.as_ref().is_none_or(|p| p.hidden)
                || hidden.get(&show).is_some_and(|h| *h >= at);
            if gone {
                continue;
            }
            let eps = in_order(eps, self.order_of(&show));
            if let Some(e) = next_up(&eps) {
                out.push((at, e.clone()));
            }
        }
        out.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        out.into_iter()
            .take(size as usize)
            .map(|(_, e)| e)
            .collect()
    }
}

/// Hidden at `at` (or later, when already so).
pub(super) fn hide(
    db: &rusqlite::Connection,
    account: &str,
    id: &str,
    at: u64,
) -> rusqlite::Result<()> {
    let was: Option<i64> = db
        .query_row("SELECT at FROM continue_hidden WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    let at = was.map_or(at, |w| (w as u64).max(at));
    db.execute(
        "INSERT OR REPLACE INTO continue_hidden(id, account, at) VALUES (?1, ?2, ?3)",
        params![id, account, at as i64],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
