//! Text and date helpers of the store: folding for search and A-Z,
//! ISO dates as unix ms, `LIKE` escaping.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Lowercase, accents dropped (NFD, combining marks out): what search and
/// A-Z compare.
pub fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// An ISO 8601 date-time (`2024-05-01T10:20:30.123Z`, `+02:00`, or a bare
/// date) as unix ms.
pub fn iso_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = s.get(r)?;
        t.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| t.parse().ok())?
    };
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || !(1..=12).contains(&mo) {
        return None;
    }
    let mut ms = days_from_civil(y, mo, d) * 86_400_000;
    if b.len() <= 10 {
        return Some(ms);
    }
    let (h, mi) = (num(11..13)?, num(14..16)?);
    let sec = if b.get(16) == Some(&b':') {
        num(17..19)?
    } else {
        0
    };
    ms += (h * 3600 + mi * 60 + sec) * 1000;
    let mut i = 19.min(b.len());
    if b.get(i) == Some(&b'.') {
        let start = i + 1;
        i = start;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        let frac = &s[start..i];
        let first3: String = frac.chars().chain("000".chars()).take(3).collect();
        ms += first3.parse::<i64>().ok()?;
    }
    match b.get(i) {
        None | Some(b'Z') => {}
        Some(&sign @ (b'+' | b'-')) => {
            let oh = num(i + 1..i + 3)?;
            let om = num(i + 4..i + 6).unwrap_or(0);
            let off = (oh * 60 + om) * 60_000;
            ms -= if sign == b'+' { off } else { -off };
        }
        _ => return None,
    }
    Some(ms)
}

/// `LIKE` with `%` and `_` taken literally.
pub(super) fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub(super) fn search_key(parts: &[&str]) -> String {
    fold(&parts.join(" "))
}
