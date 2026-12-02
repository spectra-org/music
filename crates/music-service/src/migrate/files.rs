//! The id-scoping file upgrades: `player.json`, `layout.json`, cover files.

use std::path::Path;

use serde_json::Value;
use spectra_music_core::provider::ids;

use super::backup;
use crate::engine::{Saved, load_raw, scope_saved};
use spectra_servicekit::fsutil::write_atomic;

/// `player.json` scoped (a copy kept first). True when it changed.
pub fn scope_player(dir: &Path, account: &str) -> bool {
    let path = dir.join("player.json");
    let Some(mut s): Option<Saved> = load_raw(dir) else {
        return false;
    };
    if !scope_saved(&mut s, account) {
        return false;
    }
    backup(&path);
    match serde_json::to_string(&s) {
        Ok(t) => write_atomic(&path, &t).is_ok(),
        Err(_) => false,
    }
}

/// Playlist sources of Home sections in `layout.json` scoped (genres are
/// names, merged across accounts). True when it changed.
pub fn scope_layout(dir: &Path, account: &str) -> bool {
    let path = dir.join("layout.json");
    let Some(mut v) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return false;
    };
    let mut changed = false;
    if let Some(places) = v.get_mut("places").and_then(Value::as_object_mut) {
        for layout in places.values_mut() {
            let Some(home) = layout.get_mut("home").and_then(Value::as_array_mut) else {
                continue;
            };
            for s in home {
                let playlist = s.get("kind").and_then(Value::as_str) == Some("playlist");
                let src = s.get("source").and_then(Value::as_str).unwrap_or("");
                if playlist && !src.is_empty() && ids::split(src).is_none() {
                    s["source"] = Value::String(ids::scope(account, src));
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return false;
    }
    backup(&path);
    match serde_json::to_string_pretty(&v) {
        Ok(t) => write_atomic(&path, &(t + "\n")).is_ok(),
        Err(_) => false,
    }
}

/// Unscoped cover files get the account in front
/// (`<account>@<name>`): a hard link, so paths a running app still holds
/// keep working; the old names are never used again and age out of the
/// cache (least recently used). How many were linked.
pub fn scope_covers(dir: &Path, account: &str) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in rd.flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.contains('@') || name.starts_with('.') || !e.path().is_file() {
            continue;
        }
        let to = dir.join(format!("{account}@{name}"));
        let done = to.exists()
            || std::fs::hard_link(e.path(), &to).is_ok()
            || std::fs::rename(e.path(), &to).is_ok();
        if done {
            n += 1;
        }
    }
    n
}
