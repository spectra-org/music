//! Lyrics: the server's first (OpenSubsonic `getLyricsBySongId`,
//! else Subsonic `getLyrics`), then LRCLIB when `[music.lyrics] online`.
//! Fetched by the daemon, cached in the library store per track ("none"
//! too), served to the shell with the offset applied. Never logged.

pub mod cache;
pub mod fetch;
pub mod lrc;
pub mod lrclib;
pub mod serve;
pub mod server;

use spectra_music_core::model::{MusicLyrics, MusicLyricsInfo};

use crate::config;

/// `state.music.lyrics`.
pub fn info(c: &config::Lyrics) -> MusicLyricsInfo {
    MusicLyricsInfo {
        enable: c.enable,
        online: c.online,
        look: c.look.as_str().into(),
        offset_ms: c.offset_ms,
    }
}

/// What a source looks lyrics up by (the port's).
pub use spectra_music_core::provider::LyricsQuery as Query;

/// The user's language from the locale (`de_AT.UTF-8` → `de`).
pub fn user_lang() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.is_empty())
        .map(|v| {
            v.chars()
                .take_while(char::is_ascii_alphabetic)
                .collect::<String>()
        })
        .filter(|l| l.len() == 2 && l != "C")
        .map(|l| l.to_ascii_lowercase())
}

/// `eng`/`en`/`en-US` against `en` (first two letters; ISO 639-2/T codes
/// mostly start with the 639-1 code).
fn lang_is(lang: Option<&str>, user: &str) -> bool {
    lang.is_some_and(|l| l.get(..2).is_some_and(|p| p.eq_ignore_ascii_case(user)))
}

/// The entry to show and the others: synced before plain, then the user's
/// language, then the server's order.
pub fn pick(
    mut all: Vec<MusicLyrics>,
    user: Option<&str>,
) -> (Option<MusicLyrics>, Vec<MusicLyrics>) {
    let rank = |l: &MusicLyrics| {
        (
            !l.synced,
            !user.is_some_and(|u| lang_is(l.lang.as_deref(), u)),
        )
    };
    let best = all
        .iter()
        .enumerate()
        .min_by_key(|(i, l)| (rank(l), *i))
        .map(|(i, _)| i);
    match best {
        Some(i) => {
            let l = all.remove(i);
            (Some(l), all)
        }
        None => (None, all),
    }
}

/// The lyrics as served: `offset_ms` applied (positive: earlier).
pub fn shifted(mut l: MusicLyrics, offset_ms: i32) -> MusicLyrics {
    if offset_ms != 0 {
        for line in &mut l.lines {
            line.start = line.start.map(|s| lrc::shift(s, i64::from(offset_ms)));
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use spectra_music_core::model::MusicLyricLine;

    use super::*;

    fn l(synced: bool, lang: Option<&str>, text: &str) -> MusicLyrics {
        MusicLyrics {
            synced,
            source: "server".into(),
            lines: vec![MusicLyricLine {
                start: synced.then_some(1000),
                text: text.into(),
            }],
            lang: lang.map(Into::into),
        }
    }

    #[test]
    fn picks_synced_then_language() {
        let all = vec![
            l(false, Some("deu"), "plain de"),
            l(true, Some("eng"), "synced en"),
            l(true, Some("deu"), "synced de"),
        ];
        let (p, others) = pick(all.clone(), Some("de"));
        assert_eq!(p.unwrap().lines[0].text, "synced de");
        assert_eq!(others.len(), 2);
        let (p, _) = pick(all.clone(), None);
        assert_eq!(p.unwrap().lines[0].text, "synced en", "first synced");
        let (p, _) = pick(vec![l(false, None, "a"), l(false, None, "b")], Some("fr"));
        assert_eq!(p.unwrap().lines[0].text, "a");
        assert_eq!(pick(Vec::new(), None), (None, Vec::new()));
    }

    #[test]
    fn offset_applied_when_served() {
        let s = shifted(l(true, None, "a"), 300);
        assert_eq!(s.lines[0].start, Some(700));
        let s = shifted(l(true, None, "a"), -500);
        assert_eq!(s.lines[0].start, Some(1500));
        let s = shifted(l(false, None, "a"), 300);
        assert_eq!(s.lines[0].start, None);
    }
}
