use super::*;
use crate::config::parse_music_toml;

fn cfg() -> Config {
    parse_music_toml(
        r#"
[[accounts]]
name = "navidrome"
url = "https://music.example.net"
username = "me"

[[accounts]]
name = "books"
kind = "audiobookshelf"
url = "https://abs.example.net"
separate_libraries = ["Hypno"]
"#,
    )
    .unwrap()
}

fn names(c: &Config) -> Vec<&str> {
    c.accounts.iter().map(|a| a.name.as_str()).collect()
}

#[test]
fn no_overlay_keeps_the_config() {
    let c = applied(&cfg(), &Overlay::default());
    assert_eq!(names(&c), ["navidrome", "books"]);
    let e = entries(&c);
    assert_eq!(e.len(), 2);
    assert!(
        e.iter()
            .all(|e| e.enabled && e.auto_sync && e.changed.is_empty())
    );
    assert!(e.iter().all(|e| e.origin == Origin::Config));
}

#[test]
fn entries_without_apply_are_the_config_accounts() {
    let e = entries(&cfg());
    assert_eq!(e.len(), 2);
    assert_eq!(e[1].account.name, "books");
}

#[test]
fn turned_off_leaves_the_active_list_but_stays_listed() {
    let mut o = Overlay::default();
    o.set_enabled("books", false);
    o.set_auto_sync("navidrome", false);
    let c = applied(&cfg(), &o);
    assert_eq!(names(&c), ["navidrome"]);
    let e = entries(&c);
    assert_eq!(e.len(), 2);
    assert!(!e[1].enabled);
    assert_eq!(e[1].changed, ["enabled"]);
    assert!(!e[0].auto_sync);
    assert_eq!(e[0].changed, ["auto_sync"]);
    // Back to the default: no change left.
    o.set_enabled("books", true);
    assert!(o.accounts.get("books").is_none_or(Change::is_empty));
}

#[test]
fn library_modes_replace_the_config_entries() {
    let mut o = Overlay::default();
    // Hypno is apart by name in the config; mixed here (by id).
    o.set_library("books", "lib_h", "Hypno", LibraryMode::Mixed);
    o.set_library("books", "lib_k", "Kinder", LibraryMode::Hidden);
    let c = applied(&cfg(), &o);
    let b = &c.accounts[1];
    assert!(
        b.separate_libraries.is_empty(),
        "{:?}",
        b.separate_libraries
    );
    assert_eq!(b.hide_libraries, ["lib_k"]);
    let e = entries(&c);
    assert_eq!(e[1].changed, ["library:lib_h", "library:lib_k"]);
    assert_eq!(e[1].config_mode("lib_h", "Hypno"), LibraryMode::Apart);
    assert_eq!(e[1].config_mode("lib_k", "Kinder"), LibraryMode::Mixed);
    // The same as the config: not a change.
    o.set_library("books", "lib_h", "Hypno", LibraryMode::Apart);
    let e = entries(&applied(&cfg(), &o));
    assert_eq!(e[1].changed, ["library:lib_k"]);
}

#[test]
fn applying_again_replaces_the_overlay() {
    let mut o = Overlay::default();
    o.set_enabled("books", false);
    o.set_library("navidrome", "x", "X", LibraryMode::Hidden);
    let once = applied(&cfg(), &o);
    assert_eq!(names(&once), ["navidrome"]);
    let back = applied(&once, &Overlay::default());
    assert_eq!(names(&back), ["navidrome", "books"]);
    assert!(back.accounts[0].hide_libraries.is_empty());
    // Off accounts still count as taken names.
    let mut o2 = Overlay::default();
    assert!(o2.add_to(&once, added("books")).is_err());
}

#[test]
fn reset_drops_one_accounts_changes() {
    let mut o = Overlay::default();
    o.set_enabled("books", false);
    o.set_library("books", "lib_k", "Kinder", LibraryMode::Hidden);
    o.reset("books");
    assert_eq!(names(&applied(&cfg(), &o)), ["navidrome", "books"]);
    assert!(o.accounts.is_empty());
}

fn added(name: &str) -> Added {
    Added {
        name: name.into(),
        kind: "subsonic".into(),
        url: "https://two.example.net".into(),
        username: Some("me".into()),
        proxy_auth: false,
        proxy_username: None,
        proxy_same: false,
        ..Default::default()
    }
}

#[test]
fn added_accounts_follow_the_config_ones() {
    let mut o = Overlay::default();
    o.add(added("two")).unwrap();
    let c = applied(&cfg(), &o);
    assert_eq!(names(&c), ["navidrome", "books", "two"]);
    assert_eq!(entries(&c)[2].origin, Origin::App);
    // Names stay unique, also against the config.
    assert!(o.add(added("two")).is_err());
    assert!(o.add_to(&cfg(), added("books")).is_err());
    let mut bad = added("x y");
    assert!(o.add(bad.clone()).is_err());
    bad.name = "ok".into();
    bad.url = "http://example.net".into();
    assert!(o.add(bad.clone()).is_err(), "http only to localhost");
    bad.url = "https://x.example.net".into();
    bad.kind = "jellyfin".into();
    assert!(o.add(bad).is_err(), "only built kinds");
    assert!(o.remove("two"));
    assert!(!o.remove("two"));
    assert_eq!(names(&applied(&cfg(), &o)), ["navidrome", "books"]);
}

#[test]
fn an_added_name_the_config_took_since_is_left_out() {
    let mut o = Overlay::default();
    o.add(added("late")).unwrap();
    let mut c = cfg();
    let mut a = c.accounts[0].clone();
    a.name = "late".into();
    c.accounts.push(a);
    let c = applied(&c, &o);
    assert_eq!(names(&c), ["navidrome", "books", "late"]);
    assert_eq!(entries(&c)[2].origin, Origin::Config);
}

#[test]
fn changes_for_accounts_gone_from_the_config_are_ignored() {
    let mut o = Overlay::default();
    o.set_enabled("gone", false);
    assert_eq!(names(&applied(&cfg(), &o)), ["navidrome", "books"]);
}

#[test]
fn save_and_load_round_trip() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("music").join(FILE);
    assert_eq!(load(&p), Overlay::default(), "missing: empty");
    let mut o = Overlay::default();
    o.set_enabled("books", false);
    o.add(added("two")).unwrap();
    save(&p, &o).unwrap();
    assert_eq!(load(&p), o);
    std::fs::write(&p, "{not json").unwrap();
    assert_eq!(load(&p), Overlay::default(), "unreadable: empty");
}

#[test]
fn config_lines_fold_the_changes_in() {
    let mut o = Overlay::default();
    o.set_library("books", "lib_k", "Kinder", LibraryMode::Hidden);
    o.set_enabled("books", false);
    o.add(Added {
        proxy_auth: true,
        proxy_same: true,
        ..added("two")
    })
    .unwrap();
    let c = applied(&cfg(), &o);
    let e = entries(&c);
    let b = config_lines(&e[1]);
    assert!(b.starts_with("[[accounts]]\nname = \"books\"\n"), "{b}");
    assert!(b.contains("kind = \"audiobookshelf\"\n"), "{b}");
    assert!(b.contains("hide_libraries = [\"lib_k\"]\n"), "{b}");
    assert!(b.contains("separate_libraries = [\"Hypno\"]\n"), "{b}");
    assert!(b.contains("# turned off in the app"), "{b}");
    let t = config_lines(&e[2]);
    assert!(
        t.contains("username = \"me\"\nproxy_auth = \"basic\"\nproxy_same = true\n"),
        "{t}"
    );
    assert!(!t.contains("kind ="), "subsonic is the default: {t}");
    // The lines parse back as a music.toml.
    let back = parse_music_toml(&format!("{b}\n{t}")).unwrap();
    assert_eq!(back.accounts.len(), 2);
}
