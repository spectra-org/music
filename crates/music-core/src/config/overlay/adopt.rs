//! music.toml's accounts moved into the app once, by the accounts
//! kit's rule: only where music was used before (`used_before`), never
//! again after; music.toml is never written. While music.toml still
//! declares one it stays managed there (locked); once removed, the app's
//! copy carries on.

use std::path::{Path, PathBuf};

use spectra_accounts::adopt::earlier::{self as copies, Earlier, Parse};
use spectra_accounts::adopt::restore::Restored;
use spectra_accounts::{Adoption, Declared, Store};

use super::{Added, Overlay};
use crate::config::{Account, Source, parse_music_toml, parse_spectra_toml};

/// Music ran here before: its library store exists (`<state>/music`).
pub fn used_before(music_dir: &Path) -> bool {
    music_dir.join("library.db").exists()
}

fn declared(accounts: &[Account]) -> Vec<Declared> {
    accounts
        .iter()
        .filter_map(|a| Declared::from_entry(&Added::from_config(a), "subsonic"))
        .collect()
}

/// `ov` as the kit's store, changed by `f`, and back.
fn via_store<R>(ov: &mut Overlay, f: impl FnOnce(&mut Store) -> R) -> Option<R> {
    let mut store: Store = serde_json::to_value(&*ov)
        .and_then(serde_json::from_value)
        .ok()?;
    let r = f(&mut store);
    *ov = serde_json::to_value(&store)
        .and_then(serde_json::from_value)
        .ok()?;
    Some(r)
}

/// Adopts `accounts` into `ov`. `None`: it ran before (nothing to save);
/// `Some(names)`: save `ov` (the names copied, maybe none).
pub fn adopt(ov: &mut Overlay, accounts: &[Account], used_before: bool) -> Option<Vec<String>> {
    if ov.adopted {
        return None;
    }
    let d = declared(accounts);
    match via_store(ov, |s| spectra_accounts::adopt(s, &d, used_before))? {
        Adoption::Done => None,
        Adoption::Ran(names) => Some(names),
    }
}

/// The earlier copies of music.toml and config.toml next to `src`'s file
/// (what home-manager left as `*.hm-backup`), newest first.
pub fn earlier(src: &Source) -> Vec<Earlier> {
    let Some(dir) = src.path().and_then(Path::parent) else {
        return Vec::new();
    };
    let music = |t: &str| -> Result<Vec<Declared>, String> {
        parse_music_toml(t)
            .map(|c| declared(&c.accounts))
            .map_err(|e| format!("{e:#}"))
    };
    let spectra = |t: &str| -> Result<Vec<Declared>, String> {
        parse_spectra_toml(t)
            .map(|c| declared(&c.accounts))
            .map_err(|e| format!("{e:#}"))
    };
    let files: [(PathBuf, Parse<'_>); 2] = [
        (dir.join("music.toml"), &music),
        (dir.join("config.toml"), &spectra),
    ];
    copies::read("music", &files)
}

/// Brings accounts lost before adoption back from `earlier` copies, once
/// (the kit's `restore`). `None`: it ran before; `Some`: save `ov`.
pub fn restore(
    ov: &mut Overlay,
    accounts: &[Account],
    earlier: &[Earlier],
    used_before: bool,
) -> Option<Vec<Restored>> {
    if ov.restored {
        return None;
    }
    let d = declared(accounts);
    via_store(ov, |s| {
        spectra_accounts::adopt::restore(s, &d, earlier, used_before)
    })?
}

#[cfg(test)]
mod tests {
    use super::super::{Origin, applied};
    use super::*;
    use crate::config::parse_music_toml;

    const TOML: &str = "[[accounts]]\nname = \"home\"\nkind = \"audiobookshelf\"\nurl = \"https://abs.example.net\"\napi_key_file = \"/run/secrets/abs\"\nseparate_libraries = [\"Hypno\"]\n";

    #[test]
    fn adopted_once_then_the_app_keeps_them() {
        let cfg = parse_music_toml(TOML).unwrap();
        let mut ov = Overlay::default();
        assert_eq!(
            adopt(&mut ov, &cfg.accounts, true),
            Some(vec!["home".into()])
        );
        assert!(ov.adopted);
        let a = &ov.added[0];
        assert!(a.adopted);
        assert_eq!(a.kind, "audiobookshelf");
        assert_eq!(
            a.api_key_file.as_deref(),
            Some(Path::new("/run/secrets/abs"))
        );
        assert_eq!(a.separate_libraries, ["Hypno"]);
        assert_eq!(adopt(&mut ov, &cfg.accounts, true), None, "never again");

        // While music.toml declares it: one account, managed there, locked.
        let c = applied(&cfg, &ov);
        assert_eq!(c.catalog.len(), 1);
        let e = &c.catalog[0];
        assert_eq!(e.origin, Origin::Config);
        assert!(e.adopted);
        for f in ["name", "kind", "url", "api_key_file", "separate_libraries"] {
            assert!(e.locked.iter().any(|l| l == f), "{f}: {:?}", e.locked);
        }
        assert!(
            !e.locked.iter().any(|l| l == "proxy_auth"),
            "false is unset"
        );

        // Removed from music.toml: the app's copy, the same account.
        let empty = parse_music_toml("").unwrap();
        let c = applied(&empty, &ov);
        assert_eq!(c.accounts.len(), 1);
        let e = &c.catalog[0];
        assert_eq!(e.origin, Origin::App);
        assert!(e.locked.is_empty());
        assert_eq!(e.account, cfg.accounts[0]);
    }

    /// Home-manager replaced music.toml (no accounts) before the first run
    /// with adoption, so it adopted nothing; music.toml.hm-backup still had
    /// both accounts.
    #[test]
    fn the_lost_accounts_come_back_from_the_hm_backup() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_dir = dir.path().join("spectra");
        std::fs::create_dir_all(&cfg_dir).unwrap();
        std::fs::write(cfg_dir.join("music.toml"), "enable = true\n").unwrap();
        std::fs::write(
            cfg_dir.join("music.toml.hm-backup"),
            "enable = true\n\n[lyrics]\nonline = true\n\n[[accounts]]\nname = \"navidrome\"\nurl = \"https://music.example.net\"\nusername = \"me\"\nproxy_auth = \"basic\"\nproxy_same = true\n\n[[accounts]]\nname = \"books\"\nkind = \"audiobookshelf\"\nurl = \"https://abs.example.net\"\nseparate_libraries = [\"Hypno\"]\n",
        )
        .unwrap();
        std::fs::write(cfg_dir.join("config.toml.hm-backup"), "[bar]\n").unwrap();
        let state = dir.path().join("music");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("library.db"), "").unwrap();
        let file = state.join(super::super::FILE);
        std::fs::write(
            &file,
            r#"{"version":1,"accounts":{"books":{"auto_sync":null,"enabled":null,"libraries":[{"id":"ae29","mode":"apart","name":"Hypno"},{"id":"073e","mode":"mixed","name":"Podcasts"}]}},"added":[],"adopted":true}"#,
        )
        .unwrap();

        let src = Source::App(cfg_dir.join("music.toml"));
        let cfg = crate::config::load(&src).unwrap();
        let mut ov = super::super::load(&file);
        let used = used_before(&state);
        assert_eq!(adopt(&mut ov, &cfg.accounts, used), None);
        let e = earlier(&src);
        let got = restore(&mut ov, &cfg.accounts, &e, used).unwrap();
        let names: Vec<_> = got.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["navidrome", "books"]);
        assert!(got.iter().all(|r| r.file == "music.toml.hm-backup"));
        super::super::save(&file, &ov).unwrap();

        // Read back as the service will: both, the app's own, libraries kept.
        let ov = super::super::load(&file);
        let c = applied(&cfg, &ov);
        assert_eq!(c.accounts.len(), 2);
        let nav = &c.accounts[0];
        assert_eq!(nav.name, "navidrome");
        assert_eq!(nav.proxy_auth, crate::config::ProxyAuth::Basic);
        assert!(nav.proxy_same);
        assert_eq!(nav.username.as_deref(), Some("me"));
        let books = &c.accounts[1];
        assert_eq!(books.kind, crate::config::Kind::Audiobookshelf);
        assert!(books.separate_libraries.iter().any(|l| l == "ae29"));
        assert!(
            c.catalog
                .iter()
                .all(|e| e.origin == Origin::App && e.adopted)
        );
        // Once only.
        let mut ov2 = ov.clone();
        assert_eq!(restore(&mut ov2, &cfg.accounts, &e, used), None);
        // The copies are never written.
        assert!(
            std::fs::read_to_string(cfg_dir.join("music.toml.hm-backup"))
                .unwrap()
                .contains("navidrome")
        );
    }

    #[test]
    fn a_fresh_install_stays_managed_by_music_toml() {
        let cfg = parse_music_toml(TOML).unwrap();
        let mut ov = Overlay::default();
        assert_eq!(adopt(&mut ov, &cfg.accounts, false), Some(vec![]));
        assert!(ov.adopted && ov.added.is_empty());
        let empty = parse_music_toml("").unwrap();
        assert!(
            applied(&empty, &ov).catalog.is_empty(),
            "gone with music.toml"
        );
    }

    #[test]
    fn the_file_stays_readable_by_100() {
        let cfg = parse_music_toml(TOML).unwrap();
        let mut ov = Overlay::default();
        adopt(&mut ov, &cfg.accounts, true);
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(super::super::FILE);
        super::super::save(&p, &ov).unwrap();
        assert_eq!(super::super::load(&p), ov);
        // An older reader: unknown keys ignored, `added` as it knows it.
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["added"][0]["url"], "https://abs.example.net");
        assert_eq!(v["adopted"], true);
    }
}
