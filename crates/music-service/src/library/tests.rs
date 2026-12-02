//! Store tests: folding, dates, incremental sync plans, covers, sorts,
//! playlists, reopening the file.

use spectra_music_core::model::{MusicAlbum, MusicPlaylist, MusicTrack};

use super::*;
use crate::source::{
    Album, AlbumSort, Covered, StarKind, SyncAlbum, SyncPlaylist, SyncTrack, Track,
};

fn album(id: &str, name: &str, artist: &str, cover: &str) -> SyncAlbum {
    SyncAlbum::plain(Covered::new(
        MusicAlbum {
            id: id.into(),
            name: name.into(),
            artist: artist.into(),
            artist_id: Some(format!("ar-{artist}")),
            songs: 2,
            ..Default::default()
        },
        Some(cover.into()),
    ))
}

fn track(id: &str, album: &str, title: &str) -> Track {
    Covered::new(
        MusicTrack {
            id: id.into(),
            title: title.into(),
            artist: "Röyksopp".into(),
            album: "Melody".into(),
            album_id: Some(album.into()),
            duration: 100,
            ..Default::default()
        },
        Some(format!("mf-{id}")),
    )
}

#[test]
fn folds_case_and_accents() {
    assert_eq!(fold("Björk ÉLAN Ça"), "bjork elan ca");
}

#[test]
fn iso_dates() {
    assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(iso_ms("1970-01-02"), Some(86_400_000));
    assert_eq!(iso_ms("2024-05-01T10:20:30.5Z"), Some(1_714_558_830_500));
    assert_eq!(
        iso_ms("2024-05-01T12:20:30.123456789+02:00"),
        Some(1_714_558_830_123)
    );
    assert_eq!(iso_ms("nope"), None);
}

#[test]
fn catalog_plan_is_incremental() {
    let mut l = Library::memory();
    assert!(l.is_empty());
    let a = vec![
        album("a1", "One", "X", "al-a1_1"),
        album("a2", "Two", "Y", "al-a2_1"),
    ];
    let plan = l.apply_catalog("", &a, &[], &[], false).unwrap();
    assert_eq!(plan.albums, ["a1", "a2"]);
    l.put_album(&a[0].album, &[SyncTrack::plain(track("t1", "a1", "Eple"))])
        .unwrap();
    l.put_album(&a[1].album, &[]).unwrap();
    l.finish_sync("", 5, None).unwrap();
    // Unchanged: nothing to fetch.
    let plan = l.apply_catalog("", &a, &[], &[], false).unwrap();
    assert!(plan.albums.is_empty(), "{plan:?}");
    // a2's cover id changed (Navidrome: updatedAt), a1 gone.
    let b = vec![album("a2", "Two", "Y", "al-a2_2")];
    let plan = l.apply_catalog("", &b, &[], &[], false).unwrap();
    assert_eq!(plan.albums, ["a2"]);
    assert_eq!(l.stats().albums, 1);
    assert_eq!(l.stats().tracks, 0, "a1's tracks went with it");
    assert_eq!(l.stats().synced_at, Some(5));
    // Full: everything again.
    assert_eq!(
        l.apply_catalog("", &b, &[], &[], true).unwrap().albums,
        ["a2"]
    );
}

#[test]
fn tracks_show_the_album_cover_and_search_folds() {
    let mut l = Library::memory();
    let a = vec![album("a1", "Melody A.M.", "Röyksopp", "al-a1_1")];
    l.apply_catalog("", &a, &[], &[], false).unwrap();
    assert!(l.album("a1").is_none(), "tracks not fetched yet");
    l.put_album(
        &a[0].album,
        &[
            SyncTrack::plain(track("t1", "a1", "Eple")),
            SyncTrack::plain(track("t2", "a1", "Sparks")),
        ],
    )
    .unwrap();
    let (head, tracks) = l.album("a1").unwrap();
    assert_eq!(head.item.name, "Melody A.M.");
    assert_eq!(tracks.len(), 2);
    assert!(tracks.iter().all(|t| t.cover.as_deref() == Some("al-a1_1")));
    let r = l.search("ROYKSOPP spa", 20);
    assert_eq!(r.tracks.len(), 1);
    assert_eq!(r.tracks[0].item.id, "t2");
    assert_eq!(l.search("royk", 20).albums.len(), 1);
    assert!(l.search("100%", 20).tracks.is_empty());
    assert_eq!(l.track("t1").unwrap().cover.as_deref(), Some("al-a1_1"));
}

#[test]
fn sorts_from_stored_counts_and_dates() {
    let mut l = Library::memory();
    let mut a = vec![
        album("a1", "B", "X", "c1"),
        album("a2", "a", "X", "c2"),
        album("a3", "C", "X", "c3"),
    ];
    a[0].created = Some(3);
    a[1].created = Some(1);
    a[2].created = Some(2);
    a[1].played = Some(10);
    a[1].album.item.play_count = Some(4);
    a[2].album.item.starred = true;
    l.apply_catalog("", &a, &[], &[], false).unwrap();
    let ids = |v: Vec<Album>| v.into_iter().map(|x| x.item.id).collect::<Vec<_>>();
    assert_eq!(
        ids(l.albums(AlbumSort::Newest, 0, 10, 0)),
        ["a1", "a3", "a2"]
    );
    assert_eq!(
        ids(l.albums(AlbumSort::Alpha, 0, 10, 0)),
        ["a2", "a1", "a3"]
    );
    assert_eq!(ids(l.albums(AlbumSort::Alpha, 1, 1, 0)), ["a1"]);
    assert_eq!(ids(l.albums(AlbumSort::Recent, 0, 10, 0)), ["a2"]);
    assert_eq!(ids(l.albums(AlbumSort::Frequent, 0, 10, 0)), ["a2"]);
    assert_eq!(ids(l.albums(AlbumSort::Starred, 0, 10, 0)), ["a3"]);
    let r1 = ids(l.albums(AlbumSort::Random, 0, 10, 7));
    assert_eq!(
        r1,
        ids(l.albums(AlbumSort::Random, 0, 10, 7)),
        "same seed, same order"
    );
    assert_eq!(r1.len(), 3);
    l.played("a1", None, 99);
    assert_eq!(ids(l.albums(AlbumSort::Recent, 0, 10, 0)), ["a1", "a2"]);
    l.star("a2", StarKind::Album, true, 50);
    assert_eq!(ids(l.albums(AlbumSort::Starred, 0, 10, 0)), ["a2", "a3"]);
}

#[test]
fn playlists_by_marker() {
    let mut l = Library::memory();
    let p = |changed: Option<&str>| SyncPlaylist {
        playlist: Covered::new(
            MusicPlaylist {
                id: "p1".into(),
                name: "Mix".into(),
                ..Default::default()
            },
            None,
        ),
        changed: changed.map(Into::into),
    };
    assert_eq!(
        l.apply_catalog("", &[], &[], &[p(Some("1"))], false)
            .unwrap()
            .playlists,
        ["p1"]
    );
    l.put_playlist(&p(None).playlist, &[track("t1", "a1", "x")])
        .unwrap();
    assert!(
        l.apply_catalog("", &[], &[], &[p(Some("1"))], false)
            .unwrap()
            .playlists
            .is_empty()
    );
    assert_eq!(l.playlist("p1").unwrap().1.len(), 1);
    assert_eq!(
        l.apply_catalog("", &[], &[], &[p(Some("2"))], false)
            .unwrap()
            .playlists,
        ["p1"]
    );
    l.apply_catalog("", &[], &[], &[], false).unwrap();
    assert!(l.playlist("p1").is_none());
}

#[test]
fn file_survives_reopen() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("music/library.db");
    {
        let mut l = Library::open(&path).unwrap();
        l.apply_catalog("", &[album("a1", "One", "X", "c")], &[], &[], false)
            .unwrap();
        l.finish_sync("", 42, Some("2024-01-01")).unwrap();
    }
    let l = Library::open(&path).unwrap();
    assert_eq!(l.stats().albums, 1);
    assert_eq!(l.stats().synced_at, Some(42));
    assert_eq!(l.stats().last_scan.as_deref(), Some("2024-01-01"));
    std::fs::write(&path, b"garbage").unwrap();
    let _ = std::fs::remove_file(path.with_extension("db-wal"));
    let l = Library::open(&path).unwrap();
    assert!(l.is_empty(), "a broken file is replaced");
}

/// An unscoped store (schema 2 here, so the 2-to-3 step runs too) is
/// upgraded in place: kept (no new sync), every id scoped by the default
/// account, the lyrics cache too, a copy kept as `library.db.pre086`.
#[test]
fn older_stores_upgrade_in_place_with_ids_scoped() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("library.db");
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(include_str!("schema_v3.sql")).unwrap();
        db.execute_batch(crate::lyrics::cache::SCHEMA_SQL).unwrap();
        db.execute_batch(
            "DROP INDEX tracks_artist; ALTER TABLE albums DROP COLUMN release;
             INSERT INTO meta VALUES ('synced_at', '42'), ('last_scan', 'L');
             INSERT INTO artists VALUES ('ar', 'Ann', 'ann', 1, NULL, 1);
             INSERT INTO albums(id, name, key, skey, artist, artist_id, songs, duration, cover,
               starred, marker, tracks_ok) VALUES ('x', 'X', 'x', 'x ann', 'Ann', 'ar', 1, 10,
               'al-x', 0, 'm', 1);
             INSERT INTO tracks(id, album_id, pos, title, artist, artist_id, album, duration,
               cover, starred, skey) VALUES ('t1', 'x', 0, 'One', 'Ann', 'ar', 'X', 10, 'al-x', 1,
               'one ann x');
             INSERT INTO album_genres VALUES ('x', 'Rock');
             INSERT INTO genres VALUES ('Rock', 'rock', 1, 1);
             INSERT INTO playlists(id, name, key, songs, duration, tracks_ok)
               VALUES ('p1', 'Mix', 'mix', 1, 10, 1);
             INSERT INTO playlist_tracks(playlist_id, pos, id, title, artist, artist_id, album,
               album_id, duration, cover, starred) VALUES ('p1', 0, 't1', 'One', 'Ann', 'ar', 'X',
               'x', 10, 'al-x', 1);
             INSERT INTO lyrics VALUES ('t1', 'server', 1, NULL, '[]', '[]', 0, 5);
             PRAGMA user_version = 2;",
        )
        .unwrap();
    }
    let l = Library::open_for(&path, Some("home")).unwrap();
    assert!(d.path().join("library.db.pre086").is_file(), "a copy first");
    assert_eq!(Library::version_of(&d.path().join("library.db.pre086")), 2);
    let s = l.stats();
    assert_eq!(
        (s.synced_at, s.albums, s.tracks),
        (Some(42), 1, 1),
        "kept, no new sync"
    );
    let (a, tracks) = l.album("home:x").unwrap();
    assert_eq!(a.item.account, "home");
    assert_eq!(a.item.artist_id.as_deref(), Some("home:ar"));
    assert_eq!(a.cover.as_deref(), Some("home:al-x"));
    assert_eq!(a.item.release, "single");
    assert_eq!(tracks[0].item.id, "home:t1");
    assert_eq!(tracks[0].item.album_id.as_deref(), Some("home:x"));
    assert!(tracks[0].item.starred);
    assert_eq!(l.artists()[0].item.id, "home:ar");
    let (p, pt) = l.playlist("home:p1").unwrap();
    assert_eq!(
        (p.item.account.as_str(), pt[0].item.id.as_str()),
        ("home", "home:t1")
    );
    assert_eq!(l.genres()[0].name, "Rock");
    let rock = l.albums_in(AlbumSort::Alpha, Some("Rock"), 0, 9, 0);
    assert_eq!(rock[0].item.id, "home:x");
    let lyr: String = l
        .db()
        .query_row("SELECT id FROM lyrics", [], |r| r.get(0))
        .unwrap();
    assert_eq!(lyr, "home:t1");
    drop(l);
    // Opened again: as it is.
    let l = Library::open_for(&path, Some("home")).unwrap();
    assert_eq!(l.track("home:t1").unwrap().item.title, "One");
}

/// Two accounts in one store: merged lists, one account's view, a
/// sync of one account leaves the other's rows.
#[test]
fn accounts_share_the_store() {
    let mut l = Library::memory();
    let a = |acc: &str| {
        let mut x = album(&format!("{acc}:a1"), &format!("{acc} album"), "X", "c");
        x.album.item.artist_id = Some(format!("{acc}:ar"));
        x
    };
    l.apply_catalog("home", &[a("home")], &[], &[], false)
        .unwrap();
    l.apply_catalog("work", &[a("work")], &[], &[], false)
        .unwrap();
    l.put_genres("home", &[genre("Rock", 1)]).unwrap();
    l.put_genres("work", &[genre("Rock", 2), genre("Jazz", 1)])
        .unwrap();
    let all = l.albums(AlbumSort::Alpha, 0, 9, 0);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].item.account, "work");
    let g = l.genres();
    assert_eq!(
        (g[1].name.as_str(), g[1].albums),
        ("Rock", 3),
        "summed by name"
    );
    l.set_only(Some("work".into()));
    assert_eq!(l.albums(AlbumSort::Alpha, 0, 9, 0)[0].item.id, "work:a1");
    assert_eq!(l.genres().iter().map(|g| g.albums).sum::<u32>(), 3);
    l.set_only(None);
    // A sync of `home` with nothing in it empties only `home`.
    l.apply_catalog("home", &[], &[], &[], false).unwrap();
    let left = l.albums(AlbumSort::Alpha, 0, 9, 0);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].item.id, "work:a1");
    // An account gone from the config: its rows go.
    l.keep_accounts(&["home".into()]).unwrap();
    assert!(l.albums(AlbumSort::Alpha, 0, 9, 0).is_empty());
}

fn genre(name: &str, albums: u32) -> spectra_music_core::model::MusicGenre {
    spectra_music_core::model::MusicGenre {
        id: name.into(),
        name: name.into(),
        albums,
        songs: albums,
    }
}

/// Schema 4 becomes 5 in place: the authors, series and collections
/// tables added, the rest kept, a copy first (`library.db.pre5`), and the
/// next start syncs at once so they fill.
#[test]
fn schema_4_gets_the_book_groups() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("library.db");
    {
        let mut l = Library::open(&path).unwrap();
        l.put_books(
            "abs",
            &[spectra_music_core::model::Audiobook {
                id: "abs:b1".into(),
                account: "abs".into(),
                title: "B".into(),
                ..Default::default()
            }],
        )
        .unwrap();
        l.db.execute_batch(
            "DROP TABLE book_authors; DROP TABLE book_series; DROP TABLE book_collections;
             INSERT INTO meta VALUES ('synced_at', '42');
             PRAGMA user_version = 4;",
        )
        .unwrap();
    }
    let l = Library::open_for(&path, Some("abs")).unwrap();
    assert_eq!(Library::version_of(&d.path().join("library.db.pre5")), 4);
    assert_eq!(Library::version_of(&path), 5);
    assert!(l.book("abs:b1").is_some(), "kept");
    assert_eq!(l.stats().synced_at, Some(0), "syncs at the next start");
    assert!(l.book_series().is_empty());
}

/// A store filled in the server's order (disc 2 first) still lists the
/// album by disc, then track.
#[test]
fn album_tracks_by_disc_then_track() {
    let mut l = Library::memory();
    let a = vec![album("a1", "Two Discs", "X", "c")];
    l.apply_catalog("", &a, &[], &[], false).unwrap();
    let at = |id: &str, disc: Option<u32>, n: Option<u32>| {
        let mut t = track(id, "a1", id);
        t.item.disc = disc;
        t.item.track = n;
        SyncTrack::plain(t)
    };
    l.put_album(
        &a[0].album,
        &[
            at("d2t1", Some(2), Some(1)),
            at("d2t2", Some(2), Some(2)),
            at("d1t2", Some(1), Some(2)),
            at("d1t1", Some(1), Some(1)),
            at("nodisc", None, Some(3)),
        ],
    )
    .unwrap();
    let (_, tracks) = l.album("a1").unwrap();
    let ids: Vec<&str> = tracks.iter().map(|t| t.item.id.as_str()).collect();
    assert_eq!(ids, ["d1t1", "d1t2", "nodisc", "d2t1", "d2t2"]);
}

/// Disc subtitles are kept with the album's tracks and survive the next
/// catalog sync (album lists carry none).
#[test]
fn album_disc_titles_kept() {
    let mut l = Library::memory();
    let mut a = vec![album("a1", "Two Discs", "X", "c")];
    l.apply_catalog("", &a, &[], &[], false).unwrap();
    a[0].album.item.discs = vec![spectra_music_core::model::MusicDisc {
        disc: 2,
        title: "Open Water".into(),
    }];
    l.put_album(&a[0].album, &[SyncTrack::plain(track("t1", "a1", "x"))])
        .unwrap();
    let plain = vec![album("a1", "Two Discs", "X", "c")];
    l.apply_catalog("", &plain, &[], &[], false).unwrap();
    let (head, _) = l.album("a1").unwrap();
    assert_eq!(head.item.discs.len(), 1);
    assert_eq!(head.item.discs[0].title, "Open Water");
}
