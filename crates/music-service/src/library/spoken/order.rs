//! The order of books in a series. ABS sorts a series' books by place
//! as text (`"10"` before `"Book 3"`, no place anywhere) and many books
//! have no place at all, so the store orders them itself: places with a
//! number by that number (`2.5`, `"Book 3"` = 3), then places without one,
//! then books without a place; ties by the year (only when every book of
//! the series has one), then the title naturally (`Teil 3` before `Teil
//! 10`), then the id. An order set by hand wins over all of it.
//! Author pages: the books of each series together in that order, series
//! by name, the rest by year and title.

use std::cmp::Ordering;
use std::collections::HashMap;

use spectra_music_core::model::Audiobook;

use super::super::text::fold;

/// The first number in a place: `"2.5"`, `"Book 3"` = 3.
pub(super) fn number(p: &str) -> Option<f64> {
    let start = p.find(|c: char| c.is_ascii_digit())?;
    let rest = &p[start..];
    let int = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let mut end = int;
    if let Some(frac) = rest[int..].strip_prefix('.') {
        end += 1 + frac
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(frac.len());
    }
    rest[..end].trim_end_matches('.').parse().ok()
}

/// Text with digit runs compared as numbers.
pub(super) fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let (Some(ca), Some(cb)) = (a.chars().next(), b.chars().next()) else {
            return a.len().cmp(&b.len());
        };
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let run = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
            let (na, nb) = (run(a), run(b));
            let (da, db) = (
                a[..na].trim_start_matches('0'),
                b[..nb].trim_start_matches('0'),
            );
            let o = da.len().cmp(&db.len()).then_with(|| da.cmp(db));
            if o != Ordering::Equal {
                return o;
            }
            (a, b) = (&a[na..], &b[nb..]);
        } else {
            if ca != cb {
                return ca.cmp(&cb);
            }
            (a, b) = (&a[ca.len_utf8()..], &b[cb.len_utf8()..]);
        }
    }
}

/// A place: none for empty text.
fn place(b: &Audiobook) -> Option<&str> {
    b.series_pos
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
}

/// Numbered places, then others, then none.
fn by_place(a: Option<&str>, b: Option<&str>) -> Ordering {
    let rank = |p: Option<&str>| match p {
        Some(p) => (if number(p).is_some() { 0 } else { 1 }, number(p)),
        None => (2, None),
    };
    let ((ra, na), (rb, nb)) = (rank(a), rank(b));
    ra.cmp(&rb)
        .then_with(|| match (na, nb) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => Ordering::Equal,
        })
        .then_with(|| natural(&fold(a.unwrap_or("")), &fold(b.unwrap_or(""))))
}

/// The year when every book of the group has one (a year here and there
/// would put the books without one last), then the
/// title naturally, then the id: the same order on every sync.
fn by_year_title(a: &Audiobook, b: &Audiobook, years: bool) -> Ordering {
    let year = |b: &Audiobook| if years { b.year } else { None };
    year(a)
        .cmp(&year(b))
        .then_with(|| natural(&fold(&a.title), &fold(&b.title)))
        .then_with(|| a.id.cmp(&b.id))
}

/// Every book has a year.
fn all_years<'a>(mut v: impl Iterator<Item = &'a Audiobook>) -> bool {
    v.all(|b| b.year.is_some())
}

/// Two books of one series, each with its place in it (`series_pos`).
fn in_series(a: &Audiobook, b: &Audiobook, years: bool) -> Ordering {
    by_place(place(a), place(b)).then_with(|| by_year_title(a, b, years))
}

/// A series' books in order.
pub(super) fn sort_series(v: &mut [Audiobook]) {
    let years = all_years(v.iter());
    v.sort_by(|a, b| in_series(a, b, years));
}

/// An order set by hand (`music/series-order.json`): those books first in
/// it, the rest (new since) after them in their order.
pub(super) fn by_hand(v: &mut [Audiobook], ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let at = |b: &Audiobook| ids.iter().position(|i| *i == b.id).unwrap_or(usize::MAX);
    v.sort_by_key(at);
}

/// An author's books: by series (name), each in its order, then books
/// without one by year and title.
pub(super) fn sort_author(v: &mut [Audiobook]) {
    let series = |b: &Audiobook| b.series.as_deref().map(fold);
    let mut years: HashMap<Option<String>, bool> = HashMap::new();
    for b in v.iter() {
        let e = years.entry(series(b)).or_insert(true);
        *e &= b.year.is_some();
    }
    let y = |b: &Audiobook| years.get(&series(b)).copied().unwrap_or(false);
    v.sort_by(|a, b| match (series(a), series(b)) {
        (Some(x), Some(z)) => natural(&x, &z).then_with(|| in_series(a, b, y(a))),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => by_year_title(a, b, y(a)),
    });
}

#[cfg(test)]
mod tests;
