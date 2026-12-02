//! Authors, series and collections in the store: replaced per account,
//! counts from the books that pass the filters (explicit, separate
//! libraries), ones left with nothing leave, details in order, names from
//! the books while an account has no rows yet.

use spectra_music_core::model::{
    Audiobook, BookAuthor, BookCollection, BookSeries, MediaProgress, PodcastEpisode, PodcastShow,
    SeriesEntry,
};

use super::super::super::Library;

fn book(id: &str, author: &str, secs: u32, explicit: bool) -> Audiobook {
    Audiobook {
        id: id.into(),
        account: "abs".into(),
        title: id.into(),
        authors: vec![author.into()],
        duration: secs,
        cover: Some(id.into()),
        library: Some("lb1".into()),
        library_name: Some("Books".into()),
        explicit,
        ..Default::default()
    }
}

fn author(id: &str, name: &str) -> BookAuthor {
    BookAuthor {
        id: id.into(),
        account: "abs".into(),
        name: name.into(),
        description: Some("About".into()),
        cover: Some(format!("abs:author-{id}")),
        books: 99,
        library: Some("lb1".into()),
        library_name: Some("Books".into()),
        ..Default::default()
    }
}

fn series(id: &str, name: &str, books: &[(&str, &str)]) -> BookSeries {
    BookSeries {
        id: id.into(),
        account: "abs".into(),
        name: name.into(),
        entries: books
            .iter()
            .map(|(b, s)| SeriesEntry {
                book: b.to_string(),
                sequence: Some(s.to_string()),
            })
            .collect(),
        library: Some("lb1".into()),
        library_name: Some("Books".into()),
        ..Default::default()
    }
}

fn collection(id: &str, entries: &[&str]) -> BookCollection {
    BookCollection {
        id: id.into(),
        account: "abs".into(),
        name: id.into(),
        media: "audiobook".into(),
        entries: entries.iter().map(|e| e.to_string()).collect(),
        library: Some("lb1".into()),
        library_name: Some("Books".into()),
        ..Default::default()
    }
}

fn done(at: u64) -> MediaProgress {
    MediaProgress {
        position: 10.0,
        duration: 10.0,
        finished: true,
        updated: at,
        hidden: false,
    }
}

/// Ann: b1-b3 (b3 explicit), the Salt series b2, b1, b3; Cee: only b4
/// (explicit); collections: Best (b3, b1), Spicy (b4).
fn store() -> Library {
    let mut l = Library::memory();
    l.put_books(
        "abs",
        &[
            book("abs:b1", "Ann", 10, false),
            book("abs:b2", "Ann", 20, false),
            book("abs:b3", "Ann", 30, true),
            book("abs:b4", "Cee", 40, true),
        ],
    )
    .unwrap();
    l.put_groups(
        "abs",
        &[author("abs:au1", "Ann"), author("abs:au2", "Cee")],
        &[series(
            "abs:se1",
            "Salt",
            &[("abs:b2", "1"), ("abs:b1", "2"), ("abs:b3", "3")],
        )],
        &[
            collection("abs:co1", &["abs:b3", "abs:b1"]),
            collection("abs:co2", &["abs:b4"]),
        ],
    )
    .unwrap();
    l.put_progress("abs", &[("abs:b2".into(), done(5))])
        .unwrap();
    l
}

#[test]
fn authors_count_passing_books_and_leave_when_none_pass() {
    let mut l = store();
    let a = l.book_authors();
    assert_eq!(a.len(), 1, "Cee's only book is explicit");
    assert_eq!((a[0].name.as_str(), a[0].books), ("Ann", 2));
    assert_eq!(a[0].description.as_deref(), Some("About"));
    assert_eq!(a[0].cover.as_deref(), Some("abs:author-abs:au1"));
    l.set_show_explicit(true);
    let a = l.book_authors();
    assert_eq!(a.iter().map(|a| a.books).collect::<Vec<_>>(), [3, 1]);
}

#[test]
fn series_in_order_with_finished_and_time() {
    let mut l = store();
    let s = l.book_series();
    assert_eq!(s.len(), 1);
    assert_eq!((s[0].books, s[0].finished, s[0].duration), (2, 1, 30));
    assert_eq!(s[0].cover.as_deref(), Some("abs:b2"));
    assert!(s[0].entries.is_empty(), "entries stay in the store");
    let (head, books) = l.series_detail("abs:se1").unwrap();
    assert_eq!(head.name, "Salt");
    let order: Vec<(&str, Option<&str>)> = books
        .iter()
        .map(|b| (b.id.as_str(), b.series_pos.as_deref()))
        .collect();
    assert_eq!(order, [("abs:b2", Some("1")), ("abs:b1", Some("2"))]);
    assert!(books[0].progress.as_ref().is_some_and(|p| p.finished));
    l.set_show_explicit(true);
    assert_eq!(l.series_detail("abs:se1").unwrap().1.len(), 3);
    // By name too.
    assert_eq!(l.series_named("Salt").unwrap().0.id, "abs:se1");
}

#[test]
fn author_detail_books_and_series() {
    let l = store();
    let (a, books, series) = l.author_detail("abs:au1").unwrap();
    assert_eq!((a.name.as_str(), a.books), ("Ann", 2));
    assert_eq!(books.len(), 2);
    assert_eq!(series.len(), 1);
    assert_eq!(series[0].books, 2);
    // By name, and an author with nothing passing still opens by id.
    assert_eq!(l.author_named("Ann").unwrap().0.id, "abs:au1");
    let (c, b, _) = l.author_detail("abs:au2").unwrap();
    assert_eq!((c.books, b.len()), (0, 0));
    assert!(l.author_detail("abs:nope").is_none());
}

#[test]
fn collections_pass_the_filter_and_keep_their_order() {
    let mut l = store();
    let c = l.book_collections(None);
    assert_eq!(c.len(), 1, "Spicy holds only explicit books");
    assert_eq!(
        (c[0].id.as_str(), c[0].books, c[0].duration),
        ("abs:co1", 1, 10)
    );
    let (_, items) = l.collection_detail("abs:co1").unwrap();
    assert_eq!(items.len(), 1);
    l.set_show_explicit(true);
    let (_, items) = l.collection_detail("abs:co1").unwrap();
    let ids: Vec<&str> = items.iter().map(|i| i.id()).collect();
    assert_eq!(ids, ["abs:b3", "abs:b1"]);
    assert_eq!(l.book_collections(None).len(), 2);
    assert_eq!(l.book_collections(Some("podcast")).len(), 0);
}

#[test]
fn a_playlist_of_episodes() {
    let mut l = store();
    let show = PodcastShow {
        id: "abs:s1".into(),
        account: "abs".into(),
        title: "Show".into(),
        ..Default::default()
    };
    let ep = PodcastEpisode {
        id: "abs:s1~e1".into(),
        account: "abs".into(),
        show_id: "abs:s1".into(),
        duration: 7,
        ..Default::default()
    };
    l.put_shows("abs", &[(show, vec![ep])]).unwrap();
    let mut p = collection("abs:pl1", &["abs:s1~e1", "abs:gone"]);
    p.playlist = true;
    p.media = "podcast".into();
    l.put_groups("abs", &[], &[], &[p]).unwrap();
    let c = l.book_collections(Some("podcast"));
    assert_eq!((c.len(), c[0].books, c[0].duration), (1, 1, 7));
    let (_, items) = l.collection_detail("abs:pl1").unwrap();
    assert_eq!(items[0].id(), "abs:s1~e1");
}

#[test]
fn separate_libraries_and_one_library() {
    let mut l = store();
    l.set_separate(vec![("abs".into(), "Books".into())]);
    assert!(l.book_authors().is_empty());
    assert!(l.book_series().is_empty());
    assert!(l.book_collections(None).is_empty());
    l.set_library(Some("lb1".into()));
    assert_eq!(l.book_authors().len(), 1);
    assert_eq!(l.book_series().len(), 1);
}

#[test]
fn replaced_per_account() {
    let mut l = store();
    l.put_groups("abs", &[author("abs:au1", "Ann")], &[], &[])
        .unwrap();
    assert!(l.book_series().is_empty() && l.book_collections(None).is_empty());
    let mut other = author("x:au1", "Ann");
    other.account = "x".into();
    l.put_groups("x", &[other], &[], &[]).unwrap();
    // x has no books: its author has nothing to show.
    assert_eq!(l.book_authors().len(), 1);
    l.put_groups("abs", &[], &[], &[]).unwrap();
    // No rows for abs any more: its books' names stand in (no id).
    let a = l.book_authors();
    assert_eq!(a.len(), 1);
    assert_eq!(
        (a[0].id.as_str(), a[0].name.as_str(), a[0].books),
        ("", "Ann", 2)
    );
}

#[test]
fn names_from_books_before_the_first_sync() {
    let mut l = Library::memory();
    let mut b = book("abs:b1", "Ann", 10, false);
    b.series = Some("Salt".into());
    b.series_pos = Some("1".into());
    l.put_books("abs", &[b]).unwrap();
    let a = l.book_authors();
    assert_eq!((a[0].id.as_str(), a[0].books), ("", 1));
    let s = l.book_series();
    assert_eq!(
        (s[0].id.as_str(), s[0].name.as_str(), s[0].books),
        ("", "Salt", 1)
    );
    let (_, books) = l.series_named("Salt").unwrap();
    assert_eq!(books.len(), 1);
    let (_, books, _) = l.author_named("Ann").unwrap();
    assert_eq!(books.len(), 1);
}

fn started(at: u64) -> MediaProgress {
    MediaProgress {
        position: 4.0,
        duration: 10.0,
        finished: false,
        updated: at,
        hidden: false,
    }
}

/// What is in progress and finished per
/// group, and a series' first three books for its stacked covers.
#[test]
fn groups_count_in_progress_and_finished_and_a_series_has_its_front() {
    let mut l = store();
    l.put_progress(
        "abs",
        &[("abs:b2".into(), done(5)), ("abs:b1".into(), started(6))],
    )
    .unwrap();
    let a = l.book_authors();
    assert_eq!((a[0].books, a[0].finished, a[0].in_progress), (2, 1, 1));
    let s = l.book_series();
    assert_eq!((s[0].finished, s[0].in_progress), (1, 1));
    assert_eq!(s[0].front, ["abs:b2", "abs:b1"]);
    let c = l.book_collections(None);
    assert_eq!((c[0].finished, c[0].in_progress), (0, 1));
    assert_eq!(c[0].front, ["abs:b1"]);
    l.set_show_explicit(true);
    assert_eq!(l.book_series()[0].front.len(), 3);
    let (a, _, _) = l.author_detail("abs:au1").unwrap();
    assert_eq!((a.finished, a.in_progress), (1, 1));
}

/// ABS's listing order (places as text, none anywhere), and a real
/// library: books without places, years only.
#[test]
fn series_books_in_place_order_whatever_the_server_sent() {
    let mut l = Library::memory();
    let mut books = Vec::new();
    for (id, year, series, pos) in [
        ("abs:ten", None, Some("Saga"), Some("10")),
        ("abs:third", None, Some("Saga"), Some("Book 3")),
        ("abs:none", None, Some("Saga"), None),
        ("abs:two", None, Some("Saga"), Some("2")),
        ("abs:one", None, Some("Saga"), Some("1")),
        ("abs:half", None, Some("Saga"), Some("2.5")),
        ("abs:e2011", Some(2011), Some("Eragon"), None),
        ("abs:e2005", Some(2005), Some("Eragon"), None),
        ("abs:alone", Some(1990), None, None),
    ] {
        let mut b = book(id, "Ann", 10, false);
        b.year = year;
        b.series = series.map(String::from);
        b.series_pos = pos.map(String::from);
        books.push(b);
    }
    l.put_books("abs", &books).unwrap();
    let entry = |b: &str, s: Option<&str>| SeriesEntry {
        book: b.into(),
        sequence: s.map(String::from),
    };
    // As ABS 2.37 sends them: places compared as text.
    let saga = BookSeries {
        entries: vec![
            entry("abs:one", Some("1")),
            entry("abs:two", Some("2")),
            entry("abs:half", Some("2.5")),
            entry("abs:ten", Some("10")),
            entry("abs:third", Some("Book 3")),
            entry("abs:none", None),
        ],
        ..series("abs:se1", "Saga", &[])
    };
    let eragon = BookSeries {
        entries: vec![entry("abs:e2011", None), entry("abs:e2005", None)],
        ..series("abs:se2", "Eragon", &[])
    };
    // A book in two series has each series' place.
    let other = series("abs:se3", "Other", &[("abs:third", "7")]);
    l.put_groups(
        "abs",
        &[author("abs:au1", "Ann")],
        &[saga, eragon, other],
        &[],
    )
    .unwrap();
    let ids = |v: &[Audiobook]| v.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
    let (_, v) = l.series_detail("abs:se1").unwrap();
    assert_eq!(
        ids(&v),
        [
            "abs:one",
            "abs:two",
            "abs:half",
            "abs:third",
            "abs:ten",
            "abs:none"
        ]
    );
    assert_eq!(v[3].series_pos.as_deref(), Some("Book 3"));
    let (_, v) = l.series_named("Eragon").unwrap();
    assert_eq!(ids(&v), ["abs:e2005", "abs:e2011"]);
    let (_, v) = l.series_detail("abs:se3").unwrap();
    assert_eq!(v[0].series_pos.as_deref(), Some("7"));
    // The author: each series together, in order; then the rest.
    let (_, v, _) = l.author_detail("abs:au1").unwrap();
    assert_eq!(
        ids(&v),
        [
            "abs:e2005",
            "abs:e2011",
            "abs:one",
            "abs:two",
            "abs:half",
            "abs:third",
            "abs:ten",
            "abs:none",
            "abs:alone"
        ]
    );
    // The books list of one series (before rows: by name) too.
    let q = super::super::BookQuery {
        series: Some("Saga".into()),
        ..Default::default()
    };
    assert_eq!(
        ids(&l.books(&q, 0, 40))[..3],
        ["abs:one", "abs:two", "abs:half"]
    );
}
