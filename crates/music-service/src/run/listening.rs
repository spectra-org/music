//! Podcast order and continue listening on the library side:
//! each show's order (`music` action
//! `podcast_order`, `id` + `mode` `oldest`|`newest`, none: the other one;
//! kept in `music/podcasts.json`, the config's `[music.podcasts] order` for
//! the rest), `continue_hide` (`id`: a book or an episode leaves continue
//! listening; an episode takes its show's entry; the provider is told,
//! the progress stays), `progress_reset` (`id`: back to not started), and
//! the episode after another for the player's play next.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};
use spectra_music_core::config::PodcastOrder;

use super::*;
use crate::library::spoken::{Orders, episode_track};
use crate::source::Progress;

#[derive(Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
struct Saved {
    /// Show id → `oldest` | `newest`.
    shows: BTreeMap<String, String>,
}

/// The config's default and each show's own.
pub(super) fn load(path: &Path, default: PodcastOrder) -> Orders {
    let saved: Saved = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let shows: HashMap<String, PodcastOrder> = saved
        .shows
        .iter()
        .filter_map(|(k, v)| PodcastOrder::parse(v).map(|o| (k.clone(), o)))
        .collect();
    Orders { default, shows }
}

fn save(path: &Path, o: &Orders) {
    let s = Saved {
        shows: o
            .shows
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().to_string()))
            .collect(),
    };
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let body = serde_json::to_string(&s).unwrap_or_default();
    if let Err(e) = spectra_servicekit::fsutil::write_atomic(path, &body) {
        eprintln!("music: podcasts.json: {e}");
    }
}

/// A change to where the listener is, sent to the provider.
#[derive(Debug)]
pub(super) enum Edit {
    /// Out of continue listening: `target` (an item), `entry` (what the
    /// store hides: the item, or an episode's show), at `at`.
    Hide {
        target: String,
        entry: String,
        at: u64,
    },
    Reset {
        target: String,
    },
}

impl Worker {
    /// `podcast_order`.
    pub(super) fn set_podcast_order(
        &mut self,
        show: Option<&str>,
        mode: Option<&str>,
    ) -> Result<(), &'static str> {
        let show = show.filter(|s| !s.is_empty() && s.len() <= 256);
        let Some(show) = show else {
            return Err("bad_request");
        };
        let mut l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
        let now = l.order_of(show);
        let to = match mode {
            None => match now {
                PodcastOrder::Oldest => PodcastOrder::Newest,
                PodcastOrder::Newest => PodcastOrder::Oldest,
            },
            Some(m) => PodcastOrder::parse(m).ok_or("bad_request")?,
        };
        let mut o = load(&self.podcasts_path, self.cfg.podcasts.order);
        o.shows.insert(show.to_string(), to);
        save(&self.podcasts_path, &o);
        l.set_orders(o);
        drop(l);
        self.spoken_rev += 1;
        Ok(())
    }

    /// `continue_hide` and `progress_reset`: the provider first (a hide is
    /// kept here even when it can't be told).
    pub(super) fn edit_progress(&mut self, bus: &Bus, id: u64, a: MusicActionReq) {
        let Some(target) = a.id.clone().filter(|t| !t.is_empty()) else {
            return self.done(bus, id, &a.req, Err("bad_request"));
        };
        let edit = if a.action == "continue_hide" {
            let l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
            let entry = l.episode(&target).map_or(target.clone(), |e| e.show_id);
            Edit::Hide {
                target,
                entry,
                at: self.now(),
            }
        } else {
            Edit::Reset { target }
        };
        if let Edit::Hide { entry, at, .. } = &edit {
            self.apply_edit(&Edit::Hide {
                target: String::new(),
                entry: entry.clone(),
                at: *at,
            });
        }
        self.kick();
        let Some(src) = self.source.clone() else {
            return self.done(bus, id, &a.req, Err(self.unavailable()));
        };
        let (tx, req, now) = (self.tx.clone(), a.req.clone(), self.now());
        spectra_rt::spawn(async move {
            let r = match &edit {
                Edit::Hide { target, .. } => src.hide(target).await,
                Edit::Reset { target } => src.reset(target, now).await,
            };
            let r = r.map_err(Fail::from);
            let _ = tx.send(Msg::ProgressEdited { id, req, edit, r });
        });
    }

    pub(super) fn on_progress_edited(
        &mut self,
        bus: &Bus,
        id: u64,
        req: Option<String>,
        edit: Edit,
        r: Result<(), Fail>,
    ) {
        if let Err(f) = r {
            self.request_failed(&f);
            return self.done(bus, id, &req, Err(f.kind()));
        }
        if matches!(edit, Edit::Reset { .. }) {
            self.apply_edit(&edit);
        }
        self.done(bus, id, &req, Ok(()));
    }

    fn apply_edit(&mut self, e: &Edit) {
        let mut l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
        let r = match e {
            Edit::Hide { entry, at, .. } => l.hide_continue(entry, *at),
            Edit::Reset { target } => l.reset_progress(target),
        };
        if let Err(e) = r {
            eprintln!("music: library store: {e}");
        }
        drop(l);
        self.spoken_rev += 1;
    }

    /// The player's play next: the episode after `after`
    /// in its show's order, unless `[music.podcasts] play_next` is off.
    pub(super) fn on_want_next(&mut self, after: String) {
        let next = if self.cfg.podcasts.play_next {
            let l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
            l.episode_after(&after).map(|e| episode_track(&e))
        } else {
            None
        };
        self.send_player(ToPlayer::Next {
            after,
            track: next.as_ref().map(WireTrack::of),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_kept_per_show_over_the_default() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("music/podcasts.json");
        assert_eq!(load(&p, PodcastOrder::Oldest), Orders::default());
        let mut o = load(&p, PodcastOrder::Oldest);
        o.shows.insert("abs:s".into(), PodcastOrder::Newest);
        save(&p, &o);
        let back = load(&p, PodcastOrder::Newest);
        assert_eq!(back.of("abs:s"), PodcastOrder::Newest);
        assert_eq!(back.of("abs:other"), PodcastOrder::Newest, "the default");
        assert_eq!(
            load(&p, PodcastOrder::Oldest).of("abs:other"),
            PodcastOrder::Oldest
        );
    }
}
