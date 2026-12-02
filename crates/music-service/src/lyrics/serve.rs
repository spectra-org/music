//! The daemon side's lyrics bookkeeping: one lookup per track at a
//! time, the requests waiting for it, the playing track (prefetched).

use std::collections::HashMap;

use super::fetch::Online;
use crate::config;

/// A `music_list` waiting: its bus id and `req`.
pub type Waiter = (u64, String);

pub struct Serve {
    pub cfg: config::Lyrics,
    pub online: Option<Online>,
    pub lang: Option<String>,
    /// Track id → requests waiting for its lookup.
    running: HashMap<String, Vec<Waiter>>,
    /// The playing track last seen (prefetched once per change).
    playing: Option<String>,
}

impl Serve {
    pub fn new(cfg: config::Lyrics, online: Option<Online>, lang: Option<String>) -> Self {
        Self {
            online: online.filter(|_| cfg.online),
            cfg,
            lang,
            running: HashMap::new(),
            playing: None,
        }
    }

    /// Registers a request (or a prefetch: `None`); true when a lookup
    /// must start (none runs for the track yet).
    pub fn want(&mut self, track: &str, waiter: Option<Waiter>) -> bool {
        let start = !self.running.contains_key(track);
        let w = self.running.entry(track.to_string()).or_default();
        w.extend(waiter);
        start
    }

    /// The lookup ended: who waited for it.
    pub fn done(&mut self, track: &str) -> Vec<Waiter> {
        self.running.remove(track).unwrap_or_default()
    }

    /// The playing track changed to `track` (true: prefetch it).
    pub fn playing(&mut self, track: Option<&str>) -> bool {
        if self.playing.as_deref() == track {
            return false;
        }
        self.playing = track.map(str::to_string);
        track.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_lookup_per_track() {
        let mut s = Serve::new(config::Lyrics::default(), None, None);
        assert!(s.want("t1", None), "a prefetch starts one");
        assert!(!s.want("t1", Some((1, "a".into()))), "a request joins it");
        assert!(s.want("t2", Some((2, "b".into()))));
        assert_eq!(s.done("t1"), vec![(1, "a".into())]);
        assert!(s.done("t1").is_empty());
        assert!(s.playing(Some("t1")));
        assert!(!s.playing(Some("t1")));
        assert!(!s.playing(None));
        assert!(s.playing(Some("t1")));
    }
}
