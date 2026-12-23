//! The overlay merged into the config.

use super::*;

/// The config with the overlay merged in: `accounts` are the ones in use
/// (on), `catalog` every account with what the app changed. `cfg` is the
/// config as read (its `accounts` the file's), or one applied before (then
/// its `base` counts: applying again replaces the overlay).
pub fn applied(cfg: &Config, ov: &Overlay) -> Config {
    let base = if cfg.catalog.is_empty() {
        cfg.accounts.clone()
    } else {
        cfg.base.clone()
    };
    let mut list: Vec<Entry> = base
        .iter()
        .map(|a| Entry::plain(a.clone(), Origin::Config))
        .collect();
    for a in &ov.added {
        if let Some(twin) = list.iter_mut().find(|e| e.account.name == a.name) {
            // Managed by music.toml while it declares it; an adopted
            // copy carries on once it no longer does.
            twin.adopted = a.adopted;
            if a.adopted {
                continue;
            }
            eprintln!(
                "music: the account \"{}\" added in the app is in the config now; the config's counts",
                a.name
            );
            continue;
        }
        if let Some(acc) = a.account().filter(|_| a.check().is_ok()) {
            let mut e = Entry::plain(acc, Origin::App);
            e.adopted = a.adopted;
            list.push(e);
        }
    }
    for e in &mut list {
        let Some(c) = ov.accounts.get(&e.account.name) else {
            continue;
        };
        if let Some(on) = c.enabled {
            e.enabled = on;
            if !on {
                e.changed.push("enabled".into());
            }
        }
        if let Some(on) = c.auto_sync {
            e.auto_sync = on;
            if !on {
                e.changed.push("auto_sync".into());
            }
        }
        for l in &c.libraries {
            let a = &mut e.account;
            a.hide_libraries
                .retain(|x| !names_library(x, &l.id, &l.name));
            a.separate_libraries
                .retain(|x| !names_library(x, &l.id, &l.name));
            match l.mode {
                LibraryMode::Hidden => a.hide_libraries.push(l.id.clone()),
                LibraryMode::Apart => a.separate_libraries.push(l.id.clone()),
                LibraryMode::Mixed => {}
            }
            if e.config_mode(&l.id, &l.name) != l.mode {
                e.changed.push(format!("library:{}", l.id));
            }
        }
    }
    let mut out = cfg.clone();
    out.accounts = list
        .iter()
        .filter(|e| e.enabled)
        .map(|e| e.account.clone())
        .collect();
    out.catalog = list;
    out.base = base;
    out
}

/// Every account as the app lists it: the merged catalog, or (a config not
/// merged with an overlay) the config's accounts as they are.
pub fn entries(cfg: &Config) -> Vec<Entry> {
    if !cfg.catalog.is_empty() {
        return cfg.catalog.clone();
    }
    cfg.accounts
        .iter()
        .map(|a| Entry::plain(a.clone(), Origin::Config))
        .collect()
}
