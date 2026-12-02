//! What the app changed about the accounts: `music/accounts.json` in
//! the state dir, merged over the config. The app never writes music.toml
//! (it may be a home-manager store link); a config account's server and
//! sign-in stay the config's, the overlay only turns it off, pauses its
//! automatic sync and sets its libraries Mixed / Apart / Hidden. Accounts
//! added in the app live here whole (no secrets: those are in the keyring).
//! `config_lines` gives the lines to copy into music.toml.
//!
//! The file is the accounts kit's (`spectra_accounts::store`): music.toml's
//! accounts are optional and locked, and adopted into it once (`adopt`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Account, Config, Kind, ProxyAuth, names_library};

mod adopt;
mod file;
pub use adopt::{adopt, earlier, restore, used_before};
pub use file::{FILE, load, save};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Overlay {
    pub version: u32,
    /// By account name.
    pub accounts: BTreeMap<String, Change>,
    /// Accounts added in the app, after the config's.
    pub added: Vec<Added>,
    /// music.toml's accounts were adopted; never again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adopted: bool,
    /// Lost accounts looked for in earlier copies of music.toml.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub restored: bool,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            version: 1,
            accounts: BTreeMap::new(),
            added: Vec::new(),
            adopted: false,
            restored: false,
        }
    }
}

/// One account's changes; `None`: as the config says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Change {
    pub enabled: Option<bool>,
    pub auto_sync: Option<bool>,
    pub libraries: Vec<LibraryChange>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.enabled.is_none() && self.auto_sync.is_none() && self.libraries.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct LibraryChange {
    pub id: String,
    /// Its name when set (config entries may name it).
    pub name: String,
    pub mode: LibraryMode,
}

/// A library in the merged pages, kept apart (`separate_libraries`) or
/// hidden (`hide_libraries`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LibraryMode {
    Mixed,
    Apart,
    Hidden,
}

impl LibraryMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "mixed" => Some(Self::Mixed),
            "apart" => Some(Self::Apart),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mixed => "mixed",
            Self::Apart => "apart",
            Self::Hidden => "hidden",
        }
    }
}

mod added;
pub use added::Added;

/// Where an account comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Config,
    App,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Config => "config",
            Origin::App => "app",
        }
    }
}

/// One account as the app shows it: merged, with what the app changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// With the overlay's libraries folded in.
    pub account: Account,
    pub origin: Origin,
    pub enabled: bool,
    pub auto_sync: bool,
    /// What differs from the config: `enabled`, `auto_sync`, `library:<id>`.
    pub changed: Vec<String>,
    /// The fields music.toml sets (read-only in the app, a lock);
    /// empty for the app's own.
    pub locked: Vec<String>,
    /// The app keeps a copy (adopted from music.toml).
    pub adopted: bool,
    /// The config's own library entries (for `config_mode`).
    config_hide: Vec<String>,
    config_separate: Vec<String>,
}

impl Entry {
    fn plain(account: Account, origin: Origin) -> Self {
        Self {
            config_hide: account.hide_libraries.clone(),
            config_separate: account.separate_libraries.clone(),
            locked: match origin {
                Origin::Config => added::locked_fields(&account),
                Origin::App => Vec::new(),
            },
            adopted: false,
            account,
            origin,
            enabled: true,
            auto_sync: true,
            changed: Vec::new(),
        }
    }

    /// A library's mode by the config alone.
    pub fn config_mode(&self, id: &str, name: &str) -> LibraryMode {
        mode_of(&self.config_hide, &self.config_separate, id, name)
    }

    /// A library's mode now.
    pub fn mode(&self, id: &str, name: &str) -> LibraryMode {
        let a = &self.account;
        mode_of(&a.hide_libraries, &a.separate_libraries, id, name)
    }
}

fn mode_of(hide: &[String], separate: &[String], id: &str, name: &str) -> LibraryMode {
    if hide.iter().any(|e| names_library(e, id, name)) {
        LibraryMode::Hidden
    } else if separate.iter().any(|e| names_library(e, id, name)) {
        LibraryMode::Apart
    } else {
        LibraryMode::Mixed
    }
}

impl Overlay {
    fn change(&mut self, account: &str) -> &mut Change {
        self.accounts.entry(account.to_string()).or_default()
    }

    fn tidy(&mut self, account: &str) {
        if self.accounts.get(account).is_some_and(Change::is_empty) {
            self.accounts.remove(account);
        }
    }

    /// On (the default) or off; off leaves every list, the store keeps it.
    pub fn set_enabled(&mut self, account: &str, on: bool) {
        self.change(account).enabled = (!on).then_some(false);
        self.tidy(account);
    }

    /// Automatic syncs (start, every refresh) on (the default) or paused.
    pub fn set_auto_sync(&mut self, account: &str, on: bool) {
        self.change(account).auto_sync = (!on).then_some(false);
        self.tidy(account);
    }

    pub fn set_library(&mut self, account: &str, id: &str, name: &str, mode: LibraryMode) {
        let c = self.change(account);
        c.libraries.retain(|l| l.id != id);
        c.libraries.push(LibraryChange {
            id: id.into(),
            name: name.into(),
            mode,
        });
    }

    /// Drops one account's changes (not an added account itself).
    pub fn reset(&mut self, account: &str) {
        self.accounts.remove(account);
    }

    /// Adds an account; its name must be new (`taken`) and valid.
    pub fn add(&mut self, a: Added) -> Result<(), &'static str> {
        a.check()?;
        if self.added.iter().any(|x| x.name == a.name) {
            return Err("taken");
        }
        self.added.push(a);
        Ok(())
    }

    /// Adds an account unless `config` has one of that name.
    pub fn add_to(&mut self, config: &Config, a: Added) -> Result<(), &'static str> {
        if entries(config).iter().any(|x| x.account.name == a.name) {
            return Err("taken");
        }
        self.add(a)
    }

    /// Removes an added account and its changes; false if there was none.
    pub fn remove(&mut self, name: &str) -> bool {
        let n = self.added.len();
        self.added.retain(|a| a.name != name);
        self.accounts.remove(name);
        self.added.len() != n
    }
}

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

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn list(v: &[String]) -> String {
    let items: Vec<String> = v.iter().map(|s| quoted(s)).collect();
    format!("[{}]", items.join(", "))
}

/// The `[[accounts]]` lines (music.toml) of an account as it is now, the
/// app's changes folded in ("Copy config"). Secrets are never in them.
pub fn config_lines(e: &Entry) -> String {
    let a = &e.account;
    let mut s = format!("[[accounts]]\nname = {}\n", quoted(&a.name));
    if a.kind != Kind::Subsonic {
        s.push_str(&format!("kind = {}\n", quoted(a.kind.as_str())));
    }
    s.push_str(&format!("url = {}\n", quoted(&a.url)));
    let mut opt = |k: &str, v: &Option<String>| {
        if let Some(v) = v {
            s.push_str(&format!("{k} = {}\n", quoted(v)));
        }
    };
    opt("username", &a.username);
    if a.proxy_auth == ProxyAuth::Basic {
        s.push_str("proxy_auth = \"basic\"\n");
    }
    let mut opt = |k: &str, v: &Option<String>| {
        if let Some(v) = v {
            s.push_str(&format!("{k} = {}\n", quoted(v)));
        }
    };
    opt("proxy_username", &a.proxy_username);
    if a.proxy_same {
        s.push_str("proxy_same = true\n");
    }
    for (k, v) in [
        ("password_file", a.password_file.as_ref()),
        ("api_key_file", a.api_key_file.as_ref()),
        ("proxy_password_file", a.proxy_password_file.as_ref()),
    ] {
        if let Some(p) = v {
            s.push_str(&format!("{k} = {}\n", quoted(&p.display().to_string())));
        }
    }
    for (k, v) in [
        ("password_command", &a.password_command),
        ("api_key_command", &a.api_key_command),
        ("proxy_password_command", &a.proxy_password_command),
        ("format", &a.format),
    ] {
        if let Some(v) = v {
            s.push_str(&format!("{k} = {}\n", quoted(v)));
        }
    }
    if let Some(r) = a.max_bit_rate {
        s.push_str(&format!("max_bit_rate = {r}\n"));
    }
    if !a.hide_libraries.is_empty() {
        s.push_str(&format!("hide_libraries = {}\n", list(&a.hide_libraries)));
    }
    if !a.separate_libraries.is_empty() {
        s.push_str(&format!(
            "separate_libraries = {}\n",
            list(&a.separate_libraries)
        ));
    }
    if !e.enabled {
        s.push_str("# turned off in the app (remove the account to keep it off)\n");
    }
    if !e.auto_sync {
        s.push_str("# automatic sync paused in the app\n");
    }
    s
}

#[cfg(test)]
mod tests;
