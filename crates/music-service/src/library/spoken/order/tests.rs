//! Series order: numbers (decimals, a number inside text), places without
//! a number, none last; then the year, then the title naturally.

use spectra_music_core::model::Audiobook;

use super::*;

fn b(title: &str, pos: Option<&str>, year: Option<u32>) -> Audiobook {
    Audiobook {
        id: title.into(),
        title: title.into(),
        series: Some("Saga".into()),
        series_pos: pos.map(String::from),
        year,
        ..Default::default()
    }
}

fn titles(v: &[Audiobook]) -> Vec<&str> {
    v.iter().map(|b| b.title.as_str()).collect()
}

#[test]
fn places_sort_as_numbers_with_none_last() {
    // ABS's own listing gives "10" before "Book 3"; places as numbers.
    let mut v = vec![
        b("Extra", None, None),
        b("Ten", Some("10"), None),
        b("Two", Some("2"), None),
        b("Third", Some("Book 3"), None),
        b("Half", Some("2.5"), None),
        b("One", Some("1"), None),
        b("Zero", Some("0"), None),
        b("Prequel", Some("Prequel"), None),
        b("Blank", Some(" "), None),
    ];
    sort_series(&mut v);
    assert_eq!(
        titles(&v),
        [
            "Zero", "One", "Two", "Half", "Third", "Ten", "Prequel", "Blank", "Extra"
        ]
    );
}

#[test]
fn without_places_by_year_then_title() {
    // A real library: Eragon and Känguru without places.
    let mut v = vec![
        b("Eragon - Das Erbe der Macht", None, Some(2011)),
        b("Eragon - Die Weisheit des Feuers", None, Some(2008)),
        b("Eragon - Der Auftrag des Ältesten", None, Some(2006)),
        b(
            "Eragon - Das Vermächtnis der Drachenreiter",
            None,
            Some(2005),
        ),
    ];
    sort_series(&mut v);
    assert_eq!(
        titles(&v),
        [
            "Eragon - Das Vermächtnis der Drachenreiter",
            "Eragon - Der Auftrag des Ältesten",
            "Eragon - Die Weisheit des Feuers",
            "Eragon - Das Erbe der Macht"
        ]
    );
    let mut v = vec![
        b("Teil 10", None, None),
        b("Teil 3", None, None),
        b("Teil 4", None, Some(2021)),
        b("Älter", None, None),
    ];
    // Not every book has a year: the title alone (a year here and there
    // would put the ones without it last: Känguru 2 3 1).
    sort_series(&mut v);
    assert_eq!(titles(&v), ["Älter", "Teil 3", "Teil 4", "Teil 10"]);
}

#[test]
fn no_data_at_all_is_stable_whatever_the_server_order() {
    // Känguru-Chroniken: no places, one year missing.
    let books = [
        b("Die Känguru-Offenbarung", None, Some(2014)),
        b("Die Känguru-Chroniken", None, None),
        b("Das Känguru-Manifest", None, Some(2011)),
    ];
    let want = [
        "Das Känguru-Manifest",
        "Die Känguru-Chroniken",
        "Die Känguru-Offenbarung",
    ];
    for rot in 0..3 {
        let mut v = books.to_vec();
        v.rotate_left(rot);
        sort_series(&mut v);
        assert_eq!(titles(&v), want);
    }
}

#[test]
fn an_order_by_hand_wins_and_new_books_follow() {
    let mut v = vec![
        b("Manifest", None, None),
        b("Chroniken", None, None),
        b("Offenbarung", None, None),
        b("Neu", None, None),
    ];
    let ids: Vec<String> = ["Chroniken", "Manifest", "Offenbarung", "Gone"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    by_hand(&mut v, &ids);
    assert_eq!(titles(&v), ["Chroniken", "Manifest", "Offenbarung", "Neu"]);
}

#[test]
fn equal_places_by_text_then_title() {
    let mut v = vec![
        b("B", Some("3"), None),
        b("A", Some("Book 3"), None),
        b("C", Some("3"), Some(1999)),
    ];
    sort_series(&mut v);
    assert_eq!(titles(&v), ["B", "C", "A"]);
}

#[test]
fn natural_text() {
    use std::cmp::Ordering::*;
    assert_eq!(natural("teil 3", "teil 10"), Less);
    assert_eq!(natural("rds01", "rds2"), Less);
    assert_eq!(natural("a", "a"), Equal);
    assert_eq!(natural("a2b", "a2a"), Greater);
    assert_eq!(natural("x", "x1"), Less);
}

#[test]
fn numbers_in_places() {
    assert_eq!(number("2.5"), Some(2.5));
    assert_eq!(number("Book 3"), Some(3.0));
    assert_eq!(number("1.10"), Some(1.1));
    assert_eq!(number("3."), Some(3.0));
    assert_eq!(number("Prequel"), None);
}

#[test]
fn author_books_grouped_by_series_in_order() {
    let mut v = vec![
        Audiobook {
            series: None,
            ..b("Alone", None, Some(2000))
        },
        Audiobook {
            series: Some("Zed".into()),
            ..b("Z2", Some("2"), None)
        },
        b("S10", Some("10"), None),
        b("S2", Some("2"), None),
        Audiobook {
            series: Some("Zed".into()),
            ..b("Z1", Some("1"), None)
        },
        Audiobook {
            series: None,
            ..b("Early", None, Some(1990))
        },
    ];
    sort_author(&mut v);
    assert_eq!(titles(&v), ["S2", "S10", "Z1", "Z2", "Early", "Alone"]);
}
