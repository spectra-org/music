//! LRC: `[mm:ss.xx]` time tags (several per line), `[offset:±ms]`,
//! other `[tag:value]` lines ignored, enhanced word tags `<mm:ss.xx>`
//! dropped. Text without any time tag is plain lyrics.

use spectra_music_core::model::MusicLyricLine;

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx`, `mm:ss.xxx` (also `:` before the
/// fraction) as ms.
fn time(tag: &str) -> Option<u64> {
    let (m, rest) = tag.split_once(':')?;
    let (s, frac) = match rest.find(['.', ':']) {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => (rest, ""),
    };
    let digits = |x: &str, n: std::ops::RangeInclusive<usize>| {
        n.contains(&x.len()) && x.bytes().all(|b| b.is_ascii_digit())
    };
    if !digits(m, 1..=3) || !digits(s, 1..=2) || !(frac.is_empty() || digits(frac, 1..=3)) {
        return None;
    }
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        _ => frac.parse::<u64>().ok()?,
    };
    let (m, s): (u64, u64) = (m.parse().ok()?, s.parse().ok()?);
    if s >= 60 {
        return None;
    }
    Some((m * 60 + s) * 1000 + frac_ms)
}

/// `[name:value]` with a letter name (`ar`, `ti`, `offset`, `length` …).
fn meta(tag: &str) -> Option<(&str, &str)> {
    let (k, v) = tag.split_once(':')?;
    (!k.is_empty() && k.bytes().all(|b| b.is_ascii_alphabetic() || b == b'#'))
        .then(|| (k, v.trim()))
}

/// Drops `<mm:ss.xx>` word timings.
fn strip_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        match rest[i + 1..].find('>') {
            Some(j) if time(&rest[i + 1..i + 1 + j]).is_some() => {
                out.push_str(&rest[..i]);
                rest = &rest[i + 2 + j..];
            }
            _ => {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `start - offset`, never below 0 (a positive offset shows lines earlier).
pub fn shift(start: u64, offset_ms: i64) -> u64 {
    (start as i64 - offset_ms).max(0) as u64
}

/// Lines and whether they carry times; `None` when there is no text.
pub fn parse(text: &str) -> Option<(bool, Vec<MusicLyricLine>)> {
    let mut timed: Vec<(u64, String)> = Vec::new();
    let mut plain: Vec<String> = Vec::new();
    let mut offset = 0i64;
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        let mut tagged = false;
        while let Some(body) = rest.strip_prefix('[') {
            let Some(end) = body.find(']') else { break };
            let tag = &body[..end];
            if let Some(t) = time(tag) {
                times.push(t);
            } else if let Some((k, v)) = meta(tag) {
                if k.eq_ignore_ascii_case("offset") {
                    offset = v.trim_start_matches('+').parse().unwrap_or(0);
                }
            } else {
                break;
            }
            tagged = true;
            rest = body[end + 1..].trim_start();
        }
        if !times.is_empty() {
            let line = strip_words(rest).trim().to_string();
            timed.extend(times.into_iter().map(|t| (t, line.clone())));
        } else if !tagged {
            plain.push(raw.trim().to_string());
        }
    }
    if !timed.is_empty() {
        timed.sort_by_key(|(t, _)| *t);
        if timed.iter().all(|(_, l)| l.is_empty()) {
            return None;
        }
        let lines = timed
            .into_iter()
            .map(|(t, text)| MusicLyricLine {
                start: Some(shift(t, offset)),
                text,
            })
            .collect();
        return Some((true, lines));
    }
    plain_lines(plain).map(|l| (false, l))
}

/// Plain text: blank lines at the ends dropped, runs of them kept as one.
fn plain_lines(lines: Vec<String>) -> Option<Vec<MusicLyricLine>> {
    let mut out: Vec<MusicLyricLine> = Vec::new();
    for l in lines {
        if l.is_empty() && out.last().is_none_or(|p| p.text.is_empty()) {
            continue;
        }
        out.push(MusicLyricLine {
            start: None,
            text: l,
        });
    }
    while out.last().is_some_and(|l| l.text.is_empty()) {
        out.pop();
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starts(l: &[MusicLyricLine]) -> Vec<(Option<u64>, &str)> {
        l.iter().map(|x| (x.start, x.text.as_str())).collect()
    }

    #[test]
    fn synced_lines_sorted_with_repeats_and_tags_ignored() {
        let (synced, l) = parse(
            "[ar:Someone]\n[ti:Song]\n[length: 03:20]\n\
             [00:12.30]First\n[00:05.1][01:02.345]Chorus\n[00:20]<00:20.10>Word <00:20.50>by word\n\
             [00:30.00]\nnot timed\n",
        )
        .unwrap();
        assert!(synced);
        assert_eq!(
            starts(&l),
            vec![
                (Some(5100), "Chorus"),
                (Some(12300), "First"),
                (Some(20000), "Word by word"),
                (Some(30000), ""),
                (Some(62345), "Chorus"),
            ]
        );
    }

    #[test]
    fn offset_tag_shifts_earlier_and_clamps() {
        let (_, l) = parse("[offset:+500]\n[00:00.20]a\n[00:01.00]b").unwrap();
        assert_eq!(starts(&l), vec![(Some(0), "a"), (Some(500), "b")]);
        let (_, l) = parse("[offset:-250]\n[00:01.00]b").unwrap();
        assert_eq!(starts(&l), vec![(Some(1250), "b")]);
    }

    #[test]
    fn plain_text_has_no_times() {
        let (synced, l) = parse("\n\nLine one\n\n\n\nLine two [live]\n\n").unwrap();
        assert!(!synced);
        assert_eq!(
            starts(&l),
            vec![(None, "Line one"), (None, ""), (None, "Line two [live]")]
        );
    }

    #[test]
    fn nothing_is_none() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("\n  \n[ar:x]\n"), None);
        assert_eq!(parse("[00:01.00]\n[00:02.00]"), None);
    }

    #[test]
    fn odd_brackets_are_text() {
        let (synced, l) = parse("[Chorus]\nla la").unwrap();
        assert!(!synced);
        assert_eq!(starts(&l), vec![(None, "[Chorus]"), (None, "la la")]);
        assert_eq!(time("1:5"), Some(65_000));
        assert_eq!(time("00:61"), None);
        assert_eq!(time("aa:00"), None);
        assert_eq!(time("00:01:50"), Some(1500));
    }
}
