//! The id-scoping state upgrade on an unscoped state dir: backups,
//! scoped ids, renamed covers, once; and a `player.json` an older service
//! writes afterwards (a handover).

use serde_json::{Value, json};

use super::*;
use crate::engine::load_saved;

fn old_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let m = d.path();
    let player = json!({
        "volume": 80, "shuffle": false, "repeat": "off",
        "queue": [
            {"track": {"kind": "track", "id": "t1", "title": "A", "artist": "X", "artist_id": "ar1",
              "album": "Al", "album_id": "al1", "track": 1, "disc": null, "year": null,
              "duration": 100, "cover": null, "starred": false}, "cover": "al-al1_abc"},
        ],
        "index": 0, "position": 12.5, "playing": true, "saved_at": 1, "handover": true,
        "autoplay": true, "autoplay_cfg": true, "played": ["t0", "t1"], "skips": {"t9": 2}
    });
    std::fs::write(m.join("player.json"), player.to_string()).unwrap();
    let layout = json!({"version": 1, "places": {"window": {"nav": "rail", "home": [
        {"id": "s1", "kind": "playlist", "source": "pl1", "sourceName": "Mix"},
        {"id": "s2", "kind": "genre", "source": "Rock"},
        {"id": "s3", "kind": "recent", "source": ""}
    ]}}});
    std::fs::write(m.join("layout.json"), layout.to_string()).unwrap();
    std::fs::write(m.join("search.json"), r#"{"version":1,"items":["abba"]}"#).unwrap();
    std::fs::create_dir(m.join("covers")).unwrap();
    std::fs::write(m.join("covers/al-al1_abc-600.jpg"), b"jpg").unwrap();
    std::fs::write(m.join("covers/ar-1-600.none"), b"").unwrap();
    d
}

#[test]
fn a_state_dir_from_before_086_is_scoped_once() {
    let d = old_dir();
    let m = d.path();
    let did = run(m, Some("home"));
    assert_eq!(did, ["player.json", "layout.json", "covers"]);
    // Backups of what changed, as it was.
    let old: Value =
        serde_json::from_str(&std::fs::read_to_string(m.join("player.json.pre086")).unwrap())
            .unwrap();
    assert_eq!(old["queue"][0]["track"]["id"], "t1");
    assert!(m.join("layout.json.pre086").is_file());
    assert!(
        !m.join("search.json.pre086").exists(),
        "search.json holds no ids"
    );
    // player.json
    let s = load_saved(m);
    let t = &s.queue[0];
    assert_eq!(t.track.id, "home:t1");
    assert_eq!(t.track.account, "home");
    assert_eq!(t.track.artist_id.as_deref(), Some("home:ar1"));
    assert_eq!(t.track.album_id.as_deref(), Some("home:al1"));
    assert_eq!(t.cover.as_deref(), Some("home:al-al1_abc"));
    assert_eq!(s.played, ["home:t0", "home:t1"]);
    assert_eq!(s.skips.get("home:t9"), Some(&2));
    assert_eq!(
        (s.position, s.playing, s.handover, s.volume),
        (12.5, true, true, 80)
    );
    // layout.json: playlists scoped, genres (names) not.
    let l: Value =
        serde_json::from_str(&std::fs::read_to_string(m.join("layout.json")).unwrap()).unwrap();
    let home = &l["places"]["window"]["home"];
    assert_eq!(home[0]["source"], "home:pl1");
    assert_eq!(home[1]["source"], "Rock");
    assert_eq!(home[2]["source"], "");
    assert_eq!(l["places"]["window"]["nav"], "rail");
    // Covers kept under the scoped id's name.
    let c = m.join("covers");
    assert!(c.join("home@al-al1_abc-600.jpg").is_file());
    assert!(c.join("home@ar-1-600.none").is_file());
    assert_eq!(
        crate::covers::cached(&c, "home:al-al1_abc"),
        Some(c.join("home@al-al1_abc-600.jpg").display().to_string())
    );
    assert!(crate::covers::is_none(&c, "home:ar-1"));
    assert!(
        c.join("al-al1_abc-600.jpg").is_file(),
        "the old path still works"
    );
    assert_eq!(load(m).version, VERSION);
    assert_eq!(default_account(m).as_deref(), Some("home"));
    // Once.
    assert!(run(m, Some("home")).is_empty());
    assert!(c.join("home@al-al1_abc-600.jpg").is_file());
}

#[test]
fn nothing_without_an_account_and_new_dirs_are_current() {
    let d = old_dir();
    assert!(run(d.path(), None).is_empty());
    assert_eq!(load(d.path()).version, 0);
    let fresh = d.path().join("none");
    assert!(run(&fresh, Some("home")).is_empty());
}

#[test]
fn an_older_service_writing_after_the_upgrade_is_scoped_on_load() {
    let d = old_dir();
    let m = d.path();
    run(m, Some("home"));
    // The old service saves at its handover, after the new one upgraded.
    let again = r#"{"queue":[{"track":{"kind":"track","id":"t2","title":"","artist":"",
        "artist_id":null,"album":"","album_id":"al2","track":null,"disc":null,"year":null,
        "duration":1,"cover":null,"starred":false},"cover":null}],"played":["t2"],"playing":true}"#;
    std::fs::write(m.join("player.json"), again).unwrap();
    let s = load_saved(m);
    assert_eq!(s.queue[0].track.id, "home:t2");
    assert_eq!(s.queue[0].track.album_id.as_deref(), Some("home:al2"));
    assert_eq!(s.played, ["home:t2"]);
    assert!(s.playing);
    // The first backup stays the one from before the upgrade.
    let old = std::fs::read_to_string(m.join("player.json.pre086")).unwrap();
    assert!(old.contains("\"t1\""));
}
