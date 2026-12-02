//! The state dir's one-time upgrades, versioned (`music/state.json`).
//!
//! Version 86: every id becomes provider-scoped (`<account>:<id>`). What was there
//! belongs to the default account (the first configured; there was only
//! one). At service start, before the engine reads anything:
//! - `player.json` (queue, played, skips) and `layout.json` (playlist
//!   sources) are copied to `*.pre086`, then scoped;
//! - cover files get the account in front (`<account>@<name>`, a hard
//!   link beside the old name, as
//!   `covers::file_name` names scoped ids), kept, not fetched again;
//! - `state.json` records the version and the default account.
//!
//! The library store (and its lyrics cache) is upgraded by the library
//! side when it opens it (`Library::open_for`, a `library.db.pre086` copy
//! first), so a big store never holds up playback. Every step can run
//! again: a `player.json` written by an older service after this (a
//! handover) is scoped when the engine loads it (`ids` 0), and the service
//! takes unscoped ids from clients as the default account's.

use std::path::Path;

use serde::{Deserialize, Serialize};

use spectra_servicekit::fsutil::write_atomic;

mod files;
pub use files::{scope_covers, scope_layout, scope_player};

/// The state dir's version (86: ids scoped).
pub const VERSION: u32 = 86;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub version: u32,
    /// The account unscoped ids belong to.
    pub default_account: Option<String>,
}

pub fn load(dir: &Path) -> State {
    std::fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// The account unscoped ids belong to, once the state dir is upgraded.
pub fn default_account(dir: &Path) -> Option<String> {
    load(dir).default_account
}

/// Upgrades `dir` (`<state>/music`) for `default` (the first configured
/// account). Nothing to do without an account (it runs again at the next
/// start) or once done. Returns what it did, for the log.
pub fn run(dir: &Path, default: Option<&str>) -> Vec<&'static str> {
    let mut did = Vec::new();
    let Some(a) = default else {
        return did;
    };
    if load(dir).version >= VERSION || !dir.is_dir() {
        if !dir.is_dir() {
            // A new state dir: nothing from before to scope.
            save(dir, a);
        }
        return did;
    }
    if scope_player(dir, a) {
        did.push("player.json");
    }
    if scope_layout(dir, a) {
        did.push("layout.json");
    }
    if scope_covers(&dir.join("covers"), a) > 0 {
        did.push("covers");
    }
    save(dir, a);
    did
}

fn save(dir: &Path, a: &str) {
    let s = State {
        version: VERSION,
        default_account: Some(a.to_string()),
    };
    if let Ok(t) = serde_json::to_string_pretty(&s) {
        let _ = write_atomic(&dir.join("state.json"), &(t + "\n"));
    }
}

/// `path` copied to `<path>.pre086` once (the first copy is the old one).
pub fn backup(path: &Path) {
    let mut to = path.as_os_str().to_owned();
    to.push(".pre086");
    if path.is_file() && !Path::new(&to).exists() {
        let _ = std::fs::copy(path, &to);
    }
}

#[cfg(test)]
mod tests;
