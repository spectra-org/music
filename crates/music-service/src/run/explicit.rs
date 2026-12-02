//! The explicit filter: explicit podcasts, episodes
//! and books left out of every list, or shown; switched while the app runs
//! (`music` action `explicit`, `mode` `show`|`hide`, none: the other one).
//! The choice is kept in `music/filters.json` with the config value it was
//! made under: a changed `[music] explicit` wins again (as autoplay's
//! toggle). Also `state.music.spoken`: what passes, per kind and space.

use std::path::Path;

use serde::{Deserialize, Serialize};
use spectra_music_core::model::MusicSpokenInfo;

use super::*;
use crate::config::Explicit;
use crate::library::spoken::SpokenCounts;

#[derive(Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
struct Saved {
    explicit: String,
    config: String,
}

/// Shown now: the saved choice while the config still says what it said
/// then, else the config.
pub(super) fn load(path: &Path, cfg: Explicit) -> bool {
    let saved: Option<Saved> = std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    match saved {
        Some(s) if s.config == cfg.as_str() => s.explicit == "show",
        _ => cfg == Explicit::Show,
    }
}

fn save(path: &Path, shown: bool, cfg: Explicit) {
    let s = Saved {
        explicit: if shown { "show" } else { "hide" }.into(),
        config: cfg.as_str().into(),
    };
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let body = serde_json::to_string(&s).unwrap_or_default();
    if let Err(e) = spectra_servicekit::fsutil::write_atomic(path, &body) {
        eprintln!("music: filters.json: {e}");
    }
}

impl Worker {
    /// The `explicit` action.
    pub(super) fn set_explicit(&mut self, mode: Option<&str>) -> Result<(), &'static str> {
        let shown = match mode {
            Some("show") => true,
            Some("hide") => false,
            None => !self.explicit_shown,
            Some(_) => return Err("bad_request"),
        };
        if shown != self.explicit_shown {
            self.explicit_shown = shown;
            self.spoken_rev += 1;
            save(&self.filters_path, shown, self.cfg.explicit);
            self.refresh_spoken();
        }
        Ok(())
    }

    /// The store's filter and the counts, again (at start, after a sync,
    /// after a switch).
    pub(super) fn refresh_spoken(&mut self) {
        let mut l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
        l.set_show_explicit(self.explicit_shown);
        self.spoken = l.spoken_counts();
    }

    pub(super) fn spoken_info(&self) -> MusicSpokenInfo {
        let SpokenCounts {
            books,
            shows,
            collections,
            spaces,
        } = self.spoken.clone();
        MusicSpokenInfo {
            explicit: if self.explicit_shown { "show" } else { "hide" }.into(),
            explicit_config: self.cfg.explicit.as_str().into(),
            shows,
            books,
            collections,
            spaces,
            rev: self.spoken_rev,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_holds_until_the_config_changes() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("music/filters.json");
        assert!(!load(&p, Explicit::Hide));
        assert!(load(&p, Explicit::Show));
        save(&p, true, Explicit::Hide);
        assert!(load(&p, Explicit::Hide), "switched on under hide");
        assert!(load(&p, Explicit::Show));
        save(&p, false, Explicit::Show);
        assert!(!load(&p, Explicit::Show));
        assert!(!load(&p, Explicit::Hide), "the config changed: it wins");
    }
}
