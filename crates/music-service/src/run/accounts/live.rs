//! Changes that take effect in place: a library's mode and an account's
//! automatic sync change the
//! store's filter and the providers' rules, like the explicit filter does,
//! with no reconnect, no library-side restart and no `hello` (which made
//! every client ask every list again). Only a library that becomes visible
//! is synced, in the background (its items were never stored).

use spectra_music_core::config::Config;
use spectra_music_core::config::overlay;

use super::super::*;

/// (account, entry) pairs of one rule list of every account in use.
fn pairs(
    cfg: &Config,
    of: impl Fn(&crate::config::Account) -> &Vec<String>,
) -> Vec<(String, String)> {
    cfg.accounts
        .iter()
        .flat_map(|a| of(a).iter().map(|e| (a.name.clone(), e.clone())))
        .collect()
}

/// The config without what takes effect in place (library rules, the
/// automatic sync), for "does this need a restart?".
fn hard_part(cfg: &Config) -> String {
    let mut c = cfg.clone();
    for a in c.accounts.iter_mut().chain(c.base.iter_mut()) {
        a.hide_libraries.clear();
        a.separate_libraries.clear();
    }
    let catalog: Vec<(String, bool)> = c
        .catalog
        .iter()
        .map(|e| (e.account.name.clone(), e.enabled))
        .collect();
    c.catalog.clear();
    format!("{c:?}{catalog:?}")
}

/// The two configs differ only in what takes effect in place.
pub fn soft_change(old: &Config, new: &Config) -> bool {
    hard_part(old) == hard_part(new)
}

impl Worker {
    /// Takes a config that differs only softly (`soft_change`): the store's
    /// filter, the providers' rules, the libraries in the state, the spoken
    /// counts; a library that became visible is synced in the background.
    pub(in crate::run) fn apply_soft(&mut self, new: Config) {
        let was_hidden = pairs(&self.cfg, |a| &a.hide_libraries);
        self.catalog = overlay::entries(&new);
        if new.enable {
            self.accounts = new.accounts.clone();
        }
        let hidden = pairs(&new, |a| &a.hide_libraries);
        {
            let mut l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
            l.set_separate(pairs(&new, |a| &a.separate_libraries));
            l.set_hidden(hidden.clone());
        }
        self.cfg = new;
        if let Some(fleet) = &self.source {
            for m in fleet.members() {
                if let Some(a) = self.accounts.iter().find(|a| a.name == m.account()) {
                    m.set_libraries(a.hide_libraries.clone(), a.separate_libraries.clone());
                    let libs = m.libraries();
                    // The kinds follow the visible libraries (Podcasts must come back
                    // when shown again).
                    let caps = m.capabilities();
                    if let Some(i) = self.account_info.iter_mut().find(|i| i.name == a.name) {
                        i.libraries = libs;
                        i.media = caps.kind_names();
                        i.features = caps.feature_names();
                    }
                }
            }
        }
        self.spoken_rev += 1;
        self.refresh_spoken();
        // Shown again: its items were never stored (or dropped by a sync).
        let shown: Vec<String> = was_hidden
            .iter()
            .filter(|p| !hidden.contains(p))
            .map(|(a, _)| a.clone())
            .collect();
        for a in shown {
            let _ = self.sync_account(&a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectra_music_core::config::overlay::{LibraryMode, Overlay};
    use spectra_music_core::config::parse_music_toml;

    fn cfg() -> Config {
        overlay::applied(
            &parse_music_toml(
                "[[accounts]]\nname = \"b\"\nkind = \"audiobookshelf\"\nurl = \"https://b.example.net\"\nseparate_libraries = [\"Hypno\"]\n",
            )
            .unwrap(),
            &Overlay::default(),
        )
    }

    #[test]
    fn library_modes_and_pauses_are_soft_the_rest_is_not() {
        let base = cfg();
        let mut o = Overlay::default();
        o.set_library("b", "lib_p", "Podcasts", LibraryMode::Hidden);
        o.set_auto_sync("b", false);
        assert!(soft_change(&base, &overlay::applied(&base, &o)));
        o.set_enabled("b", false);
        assert!(!soft_change(&base, &overlay::applied(&base, &o)));
        let mut other = base.clone();
        other.refresh_min = 5;
        assert!(!soft_change(&base, &other));
    }
}
