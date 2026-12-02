//! The server's lyrics replies: OpenSubsonic `getLyricsBySongId`
//! (structured, synced or not, several languages) and Subsonic `getLyrics`
//! (one plain text by artist and title).

use serde::Deserialize;
use serde_json::Value;
use spectra_music_core::model::{MusicLyricLine, MusicLyrics};

use super::lrc;

pub const SYNCED: &str = "server";
pub const PLAIN: &str = "server_plain";

/// The OpenSubsonic extensions list names `songLyrics`.
pub fn has_song_lyrics(resp: &Value) -> bool {
    resp.get("openSubsonicExtensions")
        .and_then(Value::as_array)
        .is_some_and(|l| {
            l.iter()
                .any(|e| e.get("name").and_then(Value::as_str) == Some("songLyrics"))
        })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawLine {
    start: Option<i64>,
    value: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawStructured {
    lang: Option<String>,
    synced: bool,
    offset: i64,
    line: Vec<RawLine>,
}

/// `xxx` (Navidrome: unknown) and `und` say nothing.
fn lang(l: Option<String>) -> Option<String> {
    l.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "xxx" && s != "und")
}

impl RawStructured {
    fn into_lyrics(self) -> Option<MusicLyrics> {
        let synced = self.synced && self.line.iter().all(|l| l.start.is_some());
        let lines: Vec<MusicLyricLine> = self
            .line
            .into_iter()
            .map(|l| MusicLyricLine {
                start: synced.then(|| lrc::shift(l.start.unwrap_or(0).max(0) as u64, self.offset)),
                text: l.value.trim().to_string(),
            })
            .collect();
        if lines.iter().all(|l| l.text.is_empty()) {
            return None;
        }
        Some(MusicLyrics {
            synced,
            source: SYNCED.into(),
            lines,
            lang: lang(self.lang),
        })
    }
}

/// Every usable entry of a `getLyricsBySongId` reply.
pub fn structured(resp: &Value) -> Vec<MusicLyrics> {
    let list = resp
        .get("lyricsList")
        .and_then(|l| l.get("structuredLyrics"))
        .cloned()
        .unwrap_or(Value::Null);
    serde_json::from_value::<Vec<RawStructured>>(list)
        .unwrap_or_default()
        .into_iter()
        .filter_map(RawStructured::into_lyrics)
        .collect()
}

/// A `getLyrics` reply: plain text (LRC in it is read as such).
pub fn plain(resp: &Value) -> Option<MusicLyrics> {
    let text = resp.get("lyrics")?.get("value")?.as_str()?;
    let (synced, lines) = lrc::parse(text)?;
    Some(MusicLyrics {
        synced,
        source: PLAIN.into(),
        lines,
        lang: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_entries() {
        let v: Value = serde_json::from_str(
            r#"{"lyricsList":{"structuredLyrics":[
              {"lang":"xxx","synced":false,"line":[{"value":"plain one"},{"value":"plain two"}]},
              {"lang":"eng","synced":true,"offset":100,"line":[{"start":50,"value":"a"},{"start":2000,"value":" b "}]},
              {"lang":"deu","synced":true,"line":[{"start":0,"value":""}]}
            ]}}"#,
        )
        .unwrap();
        let l = structured(&v);
        assert_eq!(l.len(), 2, "the empty one is dropped");
        assert!(!l[0].synced && l[0].lang.is_none());
        assert_eq!(l[0].lines[1].start, None);
        assert!(l[1].synced);
        assert_eq!(l[1].lang.as_deref(), Some("eng"));
        assert_eq!(
            l[1].lines
                .iter()
                .map(|x| (x.start, x.text.as_str()))
                .collect::<Vec<_>>(),
            vec![(Some(0), "a"), (Some(1900), "b")]
        );
        assert!(structured(&serde_json::json!({"lyricsList":{}})).is_empty());
    }

    #[test]
    fn synced_without_every_start_is_plain() {
        let v = serde_json::json!({"lyricsList":{"structuredLyrics":[
            {"synced":true,"line":[{"start":1,"value":"a"},{"value":"b"}]}]}});
        assert!(!structured(&v)[0].synced);
    }

    #[test]
    fn plain_reply_and_extensions() {
        let v = serde_json::json!({"lyrics":{"artist":"A","title":"T","value":"one\ntwo"}});
        let l = plain(&v).unwrap();
        assert_eq!(
            (l.synced, l.source.as_str(), l.lines.len()),
            (false, PLAIN, 2)
        );
        assert!(plain(&serde_json::json!({"lyrics":{}})).is_none());
        assert!(plain(&serde_json::json!({"lyrics":{"value":"  "}})).is_none());
        assert!(has_song_lyrics(
            &serde_json::json!({"openSubsonicExtensions":[
            {"name":"transcodeOffset","versions":[1]},{"name":"songLyrics","versions":[1]}]})
        ));
        assert!(!has_song_lyrics(
            &serde_json::json!({"openSubsonicExtensions":[]})
        ));
    }
}
