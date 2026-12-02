//! `Abs` playback: a session opened per book or episode hands out its
//! audio files; one file plays as it is, several as one mpv EDL timeline
//! (positions are the book's). Covers by item id.

use serde_json::json;
use spectra_rt::BoxFuture;

use super::{Abs, Session, map, raw};
use crate::http::Method;
use crate::source::{Covers, Opened, Progress, Res, SourceError, Streams};
use crate::subsonic::encode;

/// mpv's EDL of several files: `edl://%<len>%<url>,length=<s>;…` (the
/// length prefix lets URLs hold `;` and `,`).
pub(super) fn edl(parts: &[(String, f64)]) -> String {
    let segs: Vec<String> = parts
        .iter()
        .map(|(u, d)| {
            if *d > 0.0 {
                format!("%{}%{u},length={d:.3}", u.len())
            } else {
                format!("%{}%{u}", u.len())
            }
        })
        .collect();
    format!("edl://{}", segs.join(";"))
}

impl Abs {
    /// A session's audio file for mpv: its own address with the token, or,
    /// with a browser login's token (it changes hourly, mpv's requests
    /// can't follow), ABS's public address of the open session
    /// (`/public/session/:id/track/:index`, 1-based; no token needed).
    fn track_url(&self, session: &str, i: usize, t: &raw::Track) -> String {
        if self.tokens.renews() {
            let index = t.index.unwrap_or(i as u32 + 1);
            format!(
                "{}/public/session/{}/track/{index}",
                self.base,
                encode(session)
            )
        } else {
            self.url(&t.content_url, &[])
        }
    }
}

impl Streams for Abs {
    /// Spoken items always open a session first (`open`).
    fn stream_url(&self, _id: &str) -> String {
        String::new()
    }

    fn stream_headers(&self) -> Vec<String> {
        match &self.proxy {
            Some(b) => vec![format!("Authorization: {}", b.header())],
            // The browser login's token changes hourly: mpv gets the
            // session's public track addresses instead (`open`), so its
            // headers stay the same (a change restarts it).
            None if self.tokens.renews() => Vec::new(),
            None => vec![format!("Authorization: Bearer {}", self.tokens.access())],
        }
    }

    fn open<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Option<Opened>>> {
        Box::pin(async move {
            let path = match map::split_episode(id) {
                (i, Some(e)) => format!("/api/items/{}/play/{}", encode(i), encode(e)),
                (i, None) => format!("/api/items/{}/play", encode(i)),
            };
            let body = json!({
                "deviceInfo": {
                    "clientName": "Spectra",
                    "deviceId": format!("spectra-{}", self.identity.account),
                },
                "forceDirectPlay": true,
                "forceTranscode": false,
                "mediaPlayer": "mpv",
                "supportedMimeTypes": [
                    "audio/flac", "audio/mpeg", "audio/mp4", "audio/ogg", "audio/aac",
                    "audio/x-m4b", "audio/webm", "audio/opus", "audio/wav"
                ],
            });
            let r = self.send(Method::Post, &path, &[], Some(body)).await?;
            let s: raw::Session =
                serde_json::from_slice(&r.body).map_err(|_| SourceError::BadReply)?;
            if s.audio_tracks.is_empty() {
                return Err(SourceError::NotFound);
            }
            let mut tracks = s.audio_tracks.clone();
            tracks.sort_by(|a, b| a.start_offset.total_cmp(&b.start_offset));
            let parts: Vec<(String, f64)> = tracks
                .iter()
                .enumerate()
                .map(|(i, t)| (self.track_url(&s.id, i, t), t.duration))
                .collect();
            let url = match parts.as_slice() {
                [(u, _)] => u.clone(),
                _ => edl(&parts),
            };
            let pos = if s.current_time.is_finite() {
                s.current_time.max(0.0)
            } else {
                0.0
            };
            self.sessions
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(
                    id.to_string(),
                    Session {
                        id: s.id.clone(),
                        last: (pos, 0),
                    },
                );
            Ok(Some(Opened {
                url,
                position: pos,
                duration: if s.duration.is_finite() {
                    s.duration.max(0.0)
                } else {
                    0.0
                },
                chapters: map::chapters(&s.chapters),
                // The session has no time of its own: the progress record's.
                updated: self
                    .progress_of(id)
                    .await
                    .ok()
                    .flatten()
                    .map_or(0, |p| p.updated),
            }))
        })
    }
}

impl Covers for Abs {
    fn cover<'a>(&'a self, cover_id: &'a str, size: u32) -> BoxFuture<'a, Res<Vec<u8>>> {
        Box::pin(async move {
            // An author's image.
            if let Some(a) = cover_id.strip_prefix(super::groups::AUTHOR_COVER) {
                return self.author_image(a, size).await;
            }
            let r = self
                .send(
                    Method::Get,
                    &format!("/api/items/{}/cover", encode(cover_id)),
                    &[("width", size.to_string()), ("format", "jpeg".into())],
                    None,
                )
                .await?;
            let image = r
                .content_type
                .as_deref()
                .is_some_and(|c| c.starts_with("image/"));
            if image && !r.body.is_empty() {
                Ok(r.body)
            } else {
                Err(SourceError::BadReply)
            }
        })
    }
}
