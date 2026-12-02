//! LRCLIB (opt-in with `[music.lyrics] online`): `/api/get` by
//! artist, title, album and length, else `/api/search` by artist and
//! title. Sends nothing but those four; no account, no key.

use serde::Deserialize;
use spectra_music_core::model::MusicLyrics;

use super::{Query, lrc};
use crate::http::{NetError, Request, Transport};
use crate::source::{Res, SourceError};
use crate::subsonic::encode;

pub const SOURCE: &str = "lrclib";
/// The real service; `SPECTRA_LRCLIB_URL` replaces it for live checks.
pub const URL: &str = "https://lrclib.net";
/// Search hits whose length differs more are another recording.
const LENGTH_SLACK: f64 = 3.0;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Record {
    duration: Option<f64>,
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

impl Record {
    fn synced(&self) -> bool {
        self.synced_lyrics
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }

    fn into_lyrics(self) -> Option<MusicLyrics> {
        if self.instrumental {
            return None;
        }
        let text = [self.synced_lyrics, self.plain_lyrics]
            .into_iter()
            .flatten()
            .find(|s| !s.trim().is_empty())?;
        let (synced, lines) = lrc::parse(&text)?;
        Some(MusicLyrics {
            synced,
            source: SOURCE.into(),
            lines,
            lang: None,
        })
    }
}

async fn get(t: &Transport, url: String) -> Res<Option<Vec<u8>>> {
    let r = t(Request::get(url, None)).await.map_err(|e| match e {
        NetError::Timeout => SourceError::Timeout,
        NetError::Network(_) => SourceError::Network,
    })?;
    match r.status {
        200 => Ok(Some(r.body)),
        404 => Ok(None),
        _ => Err(SourceError::Server),
    }
}

/// The track's lyrics, `None` when LRCLIB has none (or only "instrumental").
pub async fn find(t: &Transport, base: &str, q: &Query) -> Res<Option<MusicLyrics>> {
    if q.artist.is_empty() || q.title.is_empty() {
        return Ok(None);
    }
    let base = base.trim_end_matches('/');
    let mut url = format!(
        "{base}/api/get?artist_name={}&track_name={}",
        encode(&q.artist),
        encode(&q.title)
    );
    if !q.album.is_empty() {
        url.push_str(&format!("&album_name={}", encode(&q.album)));
    }
    if q.duration > 0 {
        url.push_str(&format!("&duration={}", q.duration));
    }
    if let Some(body) = get(t, url).await? {
        let r: Record = serde_json::from_slice(&body).map_err(|_| SourceError::BadReply)?;
        return Ok(r.into_lyrics());
    }
    let url = format!(
        "{base}/api/search?artist_name={}&track_name={}",
        encode(&q.artist),
        encode(&q.title)
    );
    let Some(body) = get(t, url).await? else {
        return Ok(None);
    };
    let mut hits: Vec<Record> = serde_json::from_slice(&body).map_err(|_| SourceError::BadReply)?;
    let want = f64::from(q.duration);
    hits.retain(|h| q.duration == 0 || h.duration.is_none_or(|d| (d - want).abs() <= LENGTH_SLACK));
    // Synced first, else the search's order.
    hits.sort_by_key(|h| !h.synced());
    Ok(hits.into_iter().find_map(Record::into_lyrics))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::http::Response;

    fn q() -> Query {
        Query {
            id: "t1".into(),
            artist: "Ann & Co".into(),
            title: "Sea Song".into(),
            album: "Blue".into(),
            duration: 200,
        }
    }

    fn fake(replies: Vec<(u16, &'static str)>) -> (Transport, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (s, replies) = (seen.clone(), Arc::new(Mutex::new(replies)));
        let t: Transport = Arc::new(move |r: Request| {
            assert!(r.basic.is_none());
            s.lock().unwrap().push(r.url);
            let (status, body) = replies.lock().unwrap().remove(0);
            Box::pin(async move {
                Ok(Response {
                    status,
                    content_type: None,
                    body: body.as_bytes().to_vec(),
                    ..Default::default()
                })
            })
        });
        (t, seen)
    }

    #[spectra_rt::test]
    async fn get_synced() {
        let (t, seen) = fake(vec![(
            200,
            r#"{"id":1,"duration":200.0,"instrumental":false,"plainLyrics":"a\nb","syncedLyrics":"[00:01.00]a\n[00:02.50]b"}"#,
        )]);
        let l = find(&t, "https://lrclib.invalid/", &q())
            .await
            .unwrap()
            .unwrap();
        assert!(l.synced);
        assert_eq!(l.source, "lrclib");
        assert_eq!(l.lines[1].start, Some(2500));
        assert_eq!(
            seen.lock().unwrap()[0],
            "https://lrclib.invalid/api/get?artist_name=Ann%20%26%20Co&track_name=Sea%20Song&album_name=Blue&duration=200"
        );
    }

    #[spectra_rt::test]
    async fn not_found_searches_and_matches_length() {
        let (t, seen) = fake(vec![
            (404, r#"{"code":404}"#),
            (
                200,
                r#"[{"duration":320.0,"syncedLyrics":"[00:01.00]live"},
                    {"duration":201.0,"plainLyrics":"plain"},
                    {"duration":199.0,"syncedLyrics":"[00:01.00]studio"}]"#,
            ),
        ]);
        let l = find(&t, "https://lrclib.invalid", &q())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(l.lines[0].text, "studio");
        assert!(seen.lock().unwrap()[1].contains("/api/search?artist_name="));
    }

    #[spectra_rt::test]
    async fn none_instrumental_and_errors() {
        let (t, _) = fake(vec![(404, ""), (200, "[]")]);
        assert_eq!(find(&t, "h", &q()).await, Ok(None));
        let (t, _) = fake(vec![(200, r#"{"instrumental":true}"#)]);
        assert_eq!(find(&t, "h", &q()).await, Ok(None));
        let (t, _) = fake(vec![(500, "")]);
        assert_eq!(find(&t, "h", &q()).await, Err(SourceError::Server));
        let (t, seen) = fake(vec![]);
        let mut empty = q();
        empty.title.clear();
        assert_eq!(find(&t, "h", &empty).await, Ok(None));
        assert!(
            seen.lock().unwrap().is_empty(),
            "nothing asked without a title"
        );
    }
}
