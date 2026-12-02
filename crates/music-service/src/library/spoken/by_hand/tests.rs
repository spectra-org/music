//! A real library's series, as stored: Eragon (years, no
//! places, ABS sent them newest first) and Känguru-Chroniken (no places,
//! one year missing, ABS sent 3 1 2); an order by hand on top.

use std::collections::HashMap;

use spectra_music_core::model::{Audiobook, BookAuthor, BookSeries, SeriesEntry};

use super::super::super::Library;

fn book(
    id: &str,
    title: &str,
    author: &str,
    series: &str,
    year: Option<u32>,
    added: u64,
) -> Audiobook {
    Audiobook {
        id: id.into(),
        account: "books".into(),
        title: title.into(),
        authors: vec![author.into()],
        series: Some(series.into()),
        year,
        added: Some(added),
        library: Some("lb".into()),
        library_name: Some("Hörbücher".into()),
        ..Default::default()
    }
}

fn series(id: &str, name: &str, books: &[&str]) -> BookSeries {
    BookSeries {
        id: id.into(),
        account: "books".into(),
        name: name.into(),
        entries: books
            .iter()
            .map(|b| SeriesEntry {
                book: b.to_string(),
                sequence: None,
            })
            .collect(),
        library: Some("lb".into()),
        library_name: Some("Hörbücher".into()),
        ..Default::default()
    }
}

fn store() -> Library {
    let mut l = Library::memory();
    let cp = "Christopher Paolini";
    let mk = "Marc-Uwe Kling";
    l.put_books(
        "books",
        &[
            book(
                "books:e1",
                "Eragon - Das Vermächtnis der Drachenreiter",
                cp,
                "Eragon",
                Some(2005),
                1748874531718,
            ),
            book(
                "books:e2",
                "Eragon - Der Auftrag des Ältesten",
                cp,
                "Eragon",
                Some(2006),
                1748874530132,
            ),
            book(
                "books:e3",
                "Eragon - Die Weisheit des Feuers",
                cp,
                "Eragon",
                Some(2008),
                1748874528667,
            ),
            book(
                "books:e4",
                "Eragon - Das Erbe der Macht",
                cp,
                "Eragon",
                Some(2011),
                1748874526618,
            ),
            book(
                "books:k2",
                "Das Känguru-Manifest",
                mk,
                "Känguru-Chroniken",
                Some(2011),
                1748874524194,
            ),
            book(
                "books:k1",
                "Die Känguru-Chroniken",
                mk,
                "Känguru-Chroniken",
                None,
                1748874523416,
            ),
            book(
                "books:k3",
                "Die Känguru-Offenbarung",
                mk,
                "Känguru-Chroniken",
                Some(2014),
                1748874522486,
            ),
        ],
    )
    .unwrap();
    let author = |id: &str, name: &str| BookAuthor {
        id: id.into(),
        account: "books".into(),
        name: name.into(),
        library: Some("lb".into()),
        library_name: Some("Hörbücher".into()),
        ..Default::default()
    };
    l.put_groups(
        "books",
        &[author("books:a1", cp), author("books:a2", mk)],
        &[
            series(
                "books:se",
                "Eragon",
                &["books:e4", "books:e3", "books:e2", "books:e1"],
            ),
            series(
                "books:sk",
                "Känguru-Chroniken",
                &["books:k3", "books:k1", "books:k2"],
            ),
        ],
        &[],
    )
    .unwrap();
    l
}

fn ids(v: &[Audiobook]) -> Vec<&str> {
    v.iter().map(|b| b.id.as_str()).collect()
}

#[test]
fn eragon_by_year_kanguru_by_title_until_set_by_hand() {
    let mut l = store();
    let (_, v) = l.series_detail("books:se").unwrap();
    assert_eq!(ids(&v), ["books:e1", "books:e2", "books:e3", "books:e4"]);
    // No data: the title, the same every time (Manifest, Chroniken,
    // Offenbarung), whatever ABS sent.
    let (head, v) = l.series_detail("books:sk").unwrap();
    assert!(!head.by_hand);
    assert_eq!(ids(&v), ["books:k2", "books:k1", "books:k3"]);

    let mut o = HashMap::new();
    o.insert(
        "books:sk".to_string(),
        vec![
            "books:k1".to_string(),
            "books:k2".to_string(),
            "books:k3".to_string(),
        ],
    );
    l.set_series_orders(o);
    let (head, v) = l.series_detail("books:sk").unwrap();
    assert!(head.by_hand);
    assert_eq!(ids(&v), ["books:k1", "books:k2", "books:k3"]);
    // By name too, the author page and the series' books list.
    let (_, v) = l.series_named("Känguru-Chroniken").unwrap();
    assert_eq!(ids(&v), ["books:k1", "books:k2", "books:k3"]);
    let (_, v, _) = l.author_detail("books:a2").unwrap();
    assert_eq!(ids(&v), ["books:k1", "books:k2", "books:k3"]);
    let q = super::super::BookQuery {
        series: Some("Känguru-Chroniken".into()),
        ..Default::default()
    };
    assert_eq!(
        ids(&l.books(&q, 0, 40)),
        ["books:k1", "books:k2", "books:k3"]
    );
    // Eragon untouched.
    let (_, v, _) = l.author_detail("books:a1").unwrap();
    assert_eq!(ids(&v), ["books:e1", "books:e2", "books:e3", "books:e4"]);
}

#[test]
fn an_order_by_name_for_a_series_without_rows() {
    let mut l = Library::memory();
    l.put_books(
        "books",
        &[
            book("books:k2", "Das Känguru-Manifest", "M", "K", None, 2),
            book("books:k1", "Die Känguru-Chroniken", "M", "K", None, 1),
        ],
    )
    .unwrap();
    let mut o = HashMap::new();
    o.insert(super::series_key("", "K"), vec!["books:k1".to_string()]);
    l.set_series_orders(o);
    let (_, v) = l.series_named("K").unwrap();
    assert_eq!(ids(&v), ["books:k1", "books:k2"]);
}
