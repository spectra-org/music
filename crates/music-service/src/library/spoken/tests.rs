//! The store's podcasts and audiobooks: per-account replacement, chapters
//! kept, progress attached, sorts and filters, what to continue.

use spectra_music_core::model::{
    Audiobook, MediaChapter, MediaProgress, PodcastEpisode, PodcastShow,
};

use super::super::Library;
use super::*;

fn book(id: &str, title: &str, author: &str, added: u64) -> Audiobook {
    Audiobook {
        id: id.into(),
        account: "abs".into(),
        title: title.into(),
        authors: vec![author.into()],
        added: Some(added),
        duration: 100,
        ..Default::default()
    }
}

fn prog(pos: f64, fin: bool, at: u64) -> MediaProgress {
    MediaProgress {
        position: pos,
        duration: 100.0,
        finished: fin,
        updated: at,
        hidden: false,
    }
}

fn ep(id: &str, show: &str, published: u64) -> PodcastEpisode {
    PodcastEpisode {
        id: id.into(),
        account: "abs".into(),
        show_id: show.into(),
        show: "Show".into(),
        title: id.into(),
        published: Some(published),
        duration: 60,
        ..Default::default()
    }
}

fn ids<T>(v: &[T], f: impl Fn(&T) -> &str) -> Vec<String> {
    v.iter().map(|x| f(x).to_string()).collect()
}

#[test]
fn books_replaced_per_account_chapters_kept() {
    let mut l = Library::memory();
    let mut b1 = book("abs:1", "Beta", "Zed", 1);
    b1.chapters = vec![MediaChapter {
        title: "One".into(),
        start: 0.0,
        end: 50.0,
    }];
    l.keep_book(&b1).unwrap();
    l.put_books(
        "other",
        &[Audiobook {
            account: "other".into(),
            ..book("other:9", "X", "Y", 9)
        }],
    )
    .unwrap();
    // The listing has no chapters: the detail's stay; 2 is new.
    l.put_books(
        "abs",
        &[
            book("abs:1", "Beta", "Zed", 1),
            book("abs:2", "Alpha", "Ann", 2),
        ],
    )
    .unwrap();
    assert_eq!(l.book("abs:1").unwrap().chapters.len(), 1);
    let q = BookQuery::default();
    assert_eq!(
        ids(&l.books(&q, 0, 10), |b| &b.id),
        ["other:9", "abs:2", "abs:1"]
    );
    // Gone from the listing: gone; the other account's stay.
    l.put_books("abs", &[book("abs:2", "Alpha", "Ann", 2)])
        .unwrap();
    assert!(l.book("abs:1").is_none() && l.book("other:9").is_some());
    let t = BookQuery {
        sort: Some("title".into()),
        ..Default::default()
    };
    assert_eq!(ids(&l.books(&t, 0, 10), |b| &b.id), ["abs:2", "other:9"]);
    let a = BookQuery {
        author: Some("Ann".into()),
        ..Default::default()
    };
    assert_eq!(ids(&l.books(&a, 0, 10), |b| &b.id), ["abs:2"]);
    let s = BookQuery {
        query: Some("alp".into()),
        ..Default::default()
    };
    assert_eq!(ids(&l.books(&s, 0, 10), |b| &b.id), ["abs:2"]);
    assert_eq!(
        l.book_groups(false),
        [("Ann".to_string(), 1), ("Y".to_string(), 1)]
    );
    assert_eq!(l.spoken_count(), 2);
}

#[test]
fn series_in_order_and_continue_books() {
    let mut l = Library::memory();
    let s = |id: &str, pos: &str| Audiobook {
        series: Some("Salt".into()),
        series_pos: Some(pos.into()),
        ..book(id, id, "A", 0)
    };
    let v = vec![s("abs:a", "10"), s("abs:b", "2.5"), s("abs:c", "1")];
    l.put_books("abs", &v).unwrap();
    let q = BookQuery {
        series: Some("Salt".into()),
        ..Default::default()
    };
    assert_eq!(
        ids(&l.books(&q, 0, 10), |b| &b.id),
        ["abs:c", "abs:b", "abs:a"]
    );
    assert_eq!(l.book_groups(true), [("Salt".to_string(), 3)]);
    l.put_progress(
        "abs",
        &[
            ("abs:a".into(), prog(10.0, false, 5)),
            ("abs:b".into(), prog(20.0, false, 9)),
            ("abs:c".into(), prog(100.0, true, 7)),
        ],
    )
    .unwrap();
    assert_eq!(ids(&l.continue_books(10), |b| &b.id), ["abs:b", "abs:a"]);
    assert_eq!(l.book("abs:b").unwrap().progress.unwrap().position, 20.0);
    // An older local report does not win; a newer one does.
    l.set_progress("abs:b", &prog(1.0, false, 3)).unwrap();
    assert_eq!(l.progress_of("abs:b").unwrap().position, 20.0);
    l.set_progress("abs:b", &prog(30.0, false, 10)).unwrap();
    assert_eq!(l.progress_of("abs:b").unwrap().position, 30.0);
}

#[test]
fn shows_episodes_and_continue_episodes() {
    let mut l = Library::memory();
    let show = PodcastShow {
        id: "abs:s".into(),
        account: "abs".into(),
        title: "Show".into(),
        episodes: 3,
        ..Default::default()
    };
    let eps = vec![
        ep("abs:s~1", "abs:s", 1),
        ep("abs:s~2", "abs:s", 2),
        ep("abs:s~3", "abs:s", 3),
    ];
    l.put_shows("abs", &[(show.clone(), eps)]).unwrap();
    l.put_progress(
        "abs",
        &[
            ("abs:s~1".into(), prog(30.0, false, 50)),
            ("abs:s~2".into(), prog(100.0, true, 40)),
        ],
    )
    .unwrap();
    let (s, e) = l.show("abs:s").unwrap();
    assert_eq!(s.new_episodes, 1);
    // Oldest first by default.
    assert_eq!(ids(&e, |e| &e.id), ["abs:s~1", "abs:s~2", "abs:s~3"]);
    assert_eq!(s.order.as_deref(), Some("oldest"));
    assert_eq!(e[1].state(), "played");
    assert_eq!(l.shows()[0].new_episodes, 1);
    // One entry per show: the episode in progress.
    assert_eq!(ids(&l.continue_episodes(10), |e| &e.id), ["abs:s~1"]);
    assert_eq!(ids(&l.recent_episodes(1, 1), |e| &e.id), ["abs:s~2"]);
    assert_eq!(l.episode("abs:s~2").unwrap().title, "abs:s~2");
    // A show's detail replaces its episodes.
    l.keep_show(&show, &[ep("abs:s~4", "abs:s", 4)]).unwrap();
    assert_eq!(ids(&l.show("abs:s").unwrap().1, |e| &e.id), ["abs:s~4"]);
}

#[test]
fn spoken_tracks() {
    let mut b = book("abs:1", "Book", "Ann", 0);
    b.cover = Some("abs:1".into());
    let t = book_track(&b);
    assert_eq!(
        t.item.media,
        spectra_music_core::model::MediaKind::Audiobook
    );
    assert_eq!(
        (t.item.artist.as_str(), t.cover.as_deref()),
        ("Ann", Some("abs:1"))
    );
    let t = episode_track(&ep("abs:s~1", "abs:s", 1));
    assert_eq!(t.item.media, spectra_music_core::model::MediaKind::Podcast);
    assert_eq!(t.item.artist, "Show");
}

#[test]
fn separate_libraries_leave_merged_lists_and_have_their_own() {
    // By name (any case) or id, per account.
    let mut l = Library::memory();
    let inlib = |b: Audiobook, id: &str, name: &str| Audiobook {
        library: Some(id.into()),
        library_name: Some(name.into()),
        ..b
    };
    l.put_books(
        "abs",
        &[
            inlib(book("abs:1", "Main", "A", 1), "lb1", "Books"),
            inlib(book("abs:2", "Apart", "B", 2), "lb2", "Hypno"),
            // Stored before libraries were known: no library, always merged.
            book("abs:3", "Old", "C", 3),
        ],
    )
    .unwrap();
    let show = |id: &str, lib: &str| PodcastShow {
        id: id.into(),
        account: "abs".into(),
        title: id.into(),
        library: Some(lib.into()),
        ..Default::default()
    };
    let e = |id: &str, s: &str, lib: &str| PodcastEpisode {
        library: Some(lib.into()),
        ..ep(id, s, 1)
    };
    l.put_shows(
        "abs",
        &[
            (show("abs:s1", "lp1"), vec![e("abs:e1", "abs:s1", "lp1")]),
            (show("abs:s2", "lp2"), vec![e("abs:e2", "abs:s2", "lp2")]),
        ],
    )
    .unwrap();
    for (id, at) in [("abs:1", 5), ("abs:2", 6), ("abs:e1", 4), ("abs:e2", 7)] {
        l.set_progress(id, &prog(10.0, false, at)).unwrap();
    }
    let q = BookQuery::default();
    l.set_separate(vec![
        ("abs".into(), "hypno".into()),
        ("abs".into(), "lp2".into()),
        ("other".into(), "Books".into()),
    ]);
    assert_eq!(ids(&l.books(&q, 0, 10), |b| &b.id), ["abs:3", "abs:1"]);
    assert_eq!(ids(&l.continue_books(10), |b| &b.id), ["abs:1"]);
    assert_eq!(l.book_groups(false).len(), 2);
    assert_eq!(ids(&l.shows(), |s| &s.id), ["abs:s1"]);
    assert_eq!(ids(&l.recent_episodes(0, 10), |e| &e.id), ["abs:e1"]);
    assert_eq!(ids(&l.continue_episodes(10), |e| &e.id), ["abs:e1"]);
    // By id it is still there (a book page, a show page).
    assert!(l.book("abs:2").is_some());
    assert_eq!(l.show("abs:s2").unwrap().1.len(), 1);
    // The library's own view.
    l.set_library(Some("lb2".into()));
    assert_eq!(ids(&l.books(&q, 0, 10), |b| &b.id), ["abs:2"]);
    assert_eq!(ids(&l.continue_books(10), |b| &b.id), ["abs:2"]);
    l.set_library(Some("lp2".into()));
    assert_eq!(ids(&l.shows(), |s| &s.id), ["abs:s2"]);
    assert_eq!(ids(&l.continue_episodes(10), |e| &e.id), ["abs:e2"]);
    l.set_library(None);
    l.set_separate(Vec::new());
    assert_eq!(l.books(&q, 0, 10).len(), 3);
}

#[test]
fn explicit_items_hidden_until_shown_and_counted() {
    // Hidden by default everywhere, counts follow.
    let mut l = Library::memory();
    let x = |b: Audiobook| Audiobook {
        explicit: true,
        ..b
    };
    l.put_books(
        "abs",
        &[
            book("abs:1", "Clean", "A", 1),
            x(book("abs:2", "Rough", "B", 2)),
            Audiobook {
                library: Some("lb2".into()),
                library_name: Some("Hypno".into()),
                ..x(book("abs:3", "Apart", "C", 3))
            },
        ],
    )
    .unwrap();
    let show = |id: &str, explicit: bool| PodcastShow {
        id: id.into(),
        account: "abs".into(),
        title: id.into(),
        explicit,
        ..Default::default()
    };
    let xe = |id: &str, s: &str| PodcastEpisode {
        explicit: true,
        ..ep(id, s, 2)
    };
    l.put_shows(
        "abs",
        &[
            (show("abs:s1", true), vec![xe("abs:e1", "abs:s1")]),
            (
                show("abs:s2", false),
                vec![ep("abs:e2", "abs:s2", 1), xe("abs:e3", "abs:s2")],
            ),
        ],
    )
    .unwrap();
    l.set_progress("abs:2", &prog(5.0, false, 9)).unwrap();
    l.set_separate(vec![("abs".into(), "Hypno".into())]);
    let q = BookQuery::default();
    assert_eq!(ids(&l.books(&q, 0, 10), |b| &b.id), ["abs:1"]);
    assert!(l.continue_books(10).is_empty());
    assert_eq!(ids(&l.shows(), |s| &s.id), ["abs:s2"]);
    assert_eq!(ids(&l.recent_episodes(0, 10), |e| &e.id), ["abs:e2"]);
    assert_eq!(l.show("abs:s2").unwrap().1.len(), 1);
    let c = l.spoken_counts();
    assert_eq!((c.books, c.shows, c.spaces.len()), (1, 1, 0));

    l.set_show_explicit(true);
    assert_eq!(l.books(&q, 0, 10).len(), 2);
    assert_eq!(ids(&l.continue_books(10), |b| &b.id), ["abs:2"]);
    assert_eq!(l.shows().len(), 2);
    assert_eq!(l.show("abs:s2").unwrap().1.len(), 2);
    let c = l.spoken_counts();
    assert_eq!((c.books, c.shows), (2, 2));
    assert_eq!(
        c.spaces,
        [spectra_music_core::model::MusicSpaceInfo {
            id: "lb2".into(),
            name: "Hypno".into(),
            account: "abs".into(),
            media: "audiobook".into(),
            count: 1,
        }]
    );
}

#[test]
fn a_hidden_library_counts_zero_at_once() {
    // Hidden in the app, its shows leave the counts before a
    // sync drops them; shown again, back.
    let mut l = Library::memory();
    let s = PodcastShow {
        id: "abs:s".into(),
        account: "abs".into(),
        library: Some("lib-pods".into()),
        library_name: Some("Podcasts".into()),
        ..Default::default()
    };
    l.put_shows("abs", &[(s, vec![])]).unwrap();
    assert_eq!(l.spoken_counts().shows, 1);
    l.set_hidden(vec![("abs".into(), "lib-pods".into())]);
    assert_eq!(l.spoken_counts().shows, 0);
    l.set_hidden(vec![("abs".into(), "podcasts".into())]);
    assert_eq!(l.spoken_counts().shows, 0, "by name, any case");
    l.set_hidden(Vec::new());
    assert_eq!(l.spoken_counts().shows, 1);
}

#[test]
fn a_kind_with_nothing_passing_counts_zero() {
    // The empty-kind rule: only explicit shows -> no podcasts to show.
    let mut l = Library::memory();
    let s = PodcastShow {
        id: "abs:s".into(),
        account: "abs".into(),
        explicit: true,
        ..Default::default()
    };
    l.put_shows("abs", &[(s, vec![])]).unwrap();
    assert_eq!(l.spoken_counts().shows, 0);
    l.set_show_explicit(true);
    assert_eq!(l.spoken_counts().shows, 1);
}

#[test]
fn groups_and_shows_with_only_explicit_items_leave() {
    // Authors and series of explicit books only, and
    // shows whose every episode is explicit, are left out while hiding.
    let mut l = Library::memory();
    let x = |b: Audiobook| Audiobook {
        explicit: true,
        series: Some("Dark".into()),
        ..b
    };
    l.put_books(
        "abs",
        &[
            book("abs:1", "Clean", "Ann", 1),
            x(book("abs:2", "Rough", "Rex", 2)),
            x(book("abs:3", "Rough 2", "Ann", 3)),
        ],
    )
    .unwrap();
    let show = |id: &str| PodcastShow {
        id: id.into(),
        account: "abs".into(),
        title: id.into(),
        ..Default::default()
    };
    let xe = |id: &str, s: &str| PodcastEpisode {
        explicit: true,
        ..ep(id, s, 2)
    };
    l.put_shows(
        "abs",
        &[
            (
                show("abs:s1"),
                vec![xe("abs:e1", "abs:s1"), xe("abs:e2", "abs:s1")],
            ),
            (
                show("abs:s2"),
                vec![ep("abs:e3", "abs:s2", 1), xe("abs:e4", "abs:s2")],
            ),
            (show("abs:s3"), vec![]),
        ],
    )
    .unwrap();
    assert_eq!(l.book_groups(false), [("Ann".to_string(), 1)]);
    assert!(l.book_groups(true).is_empty());
    assert_eq!(ids(&l.shows(), |s| &s.id), ["abs:s2", "abs:s3"]);
    // The newest passing episode's date; none for an empty show.
    let s = l.shows();
    assert_eq!((s[0].latest, s[1].latest), (Some(1), None));
    assert_eq!(l.spoken_counts().shows, 2);
    l.set_show_explicit(true);
    assert_eq!(
        l.book_groups(false),
        [("Ann".to_string(), 2), ("Rex".to_string(), 1)]
    );
    assert_eq!(l.book_groups(true), [("Dark".to_string(), 2)]);
    assert_eq!(l.shows().len(), 3);
    assert_eq!(l.spoken_counts().shows, 3);
}
