//! `Abs` progress: through the open playback session when there is
//! one (`/api/session/:id/sync`, closed with `/close`; ABS counts the
//! listening time), else straight to `/api/me/progress`. A finished item
//! is marked finished explicitly too.

use serde_json::json;
use spectra_music_core::model::MediaProgress;
use spectra_rt::BoxFuture;

use super::{Abs, map, raw};
use crate::http::Method;
use crate::source::{Progress, Res, SourceError};
use crate::subsonic::encode;

/// `/api/me/progress/<item>[/<episode>]`.
fn progress_path(id: &str) -> String {
    match map::split_episode(id) {
        (i, Some(e)) => format!("/api/me/progress/{}/{}", encode(i), encode(e)),
        (i, None) => format!("/api/me/progress/{}", encode(i)),
    }
}

/// Seconds listened since the last report: the wall time, but never more
/// than the position moved (a seek forward is not listening).
pub(super) fn listened(last: (f64, u64), p: &MediaProgress) -> f64 {
    if last.1 == 0 {
        return 0.0;
    }
    let wall = p.updated.saturating_sub(last.1) as f64 / 1000.0;
    wall.min((p.position - last.0).max(0.0)).max(0.0)
}

impl Abs {
    /// The id of `id`'s progress record (`None`: it has none).
    async fn record(&self, id: &str) -> Res<Option<String>> {
        match self.get::<raw::Progress>(&progress_path(id), &[]).await {
            Ok(p) if !p.id.is_empty() => Ok(Some(p.id)),
            Ok(_) | Err(SourceError::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    async fn patch(&self, id: &str, p: &MediaProgress) -> Res<()> {
        let progress = if p.duration > 0.0 {
            (p.position / p.duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let body = json!({
            "currentTime": p.position,
            "duration": p.duration,
            "isFinished": p.finished,
            "progress": if p.finished { 1.0 } else { progress },
        });
        self.send(Method::Patch, &progress_path(id), &[], Some(body))
            .await
            .map(|_| ())
    }

    /// Sync (or close) the session of `id`; `false`: none is open.
    async fn session(&self, id: &str, p: &MediaProgress, close: bool) -> Res<bool> {
        let s = {
            let mut m = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            if close {
                m.remove(id)
            } else {
                m.get(id).cloned()
            }
        };
        let Some(s) = s else {
            return Ok(false);
        };
        let body = json!({
            "currentTime": p.position,
            "timeListened": listened(s.last, p),
            "duration": p.duration,
        });
        let what = if close { "close" } else { "sync" };
        let path = format!("/api/session/{}/{what}", encode(&s.id));
        match self.send(Method::Post, &path, &[], Some(body)).await {
            Ok(_) => {}
            // ABS forgot it (a restart): progress goes the plain way.
            Err(SourceError::NotFound) => {
                self.sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(id);
                return Ok(false);
            }
            Err(e) => return Err(e),
        }
        if !close
            && let Some(x) = self
                .sessions
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_mut(id)
        {
            x.last = (p.position, p.updated);
        }
        Ok(true)
    }
}

impl Progress for Abs {
    fn progress_of<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Option<MediaProgress>>> {
        Box::pin(async move {
            match self.get::<raw::Progress>(&progress_path(id), &[]).await {
                Ok(p) => Ok(Some(map::progress(&p).1)),
                Err(SourceError::NotFound) => Ok(None),
                Err(e) => Err(e),
            }
        })
    }

    fn report<'a>(&'a self, id: &'a str, p: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            if !self.session(id, p, false).await? || p.finished {
                self.patch(id, p).await?;
            }
            Ok(())
        })
    }

    fn close<'a>(&'a self, id: &'a str, p: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            if !self.session(id, p, true).await? || p.finished {
                self.patch(id, p).await?;
            }
            Ok(())
        })
    }

    /// `GET /api/me/progress/:record/remove-from-continue-listening` (ABS
    /// 2.37 MeController): the progress stays, flagged hidden.
    fn hide<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let Some(rec) = self.record(id).await? else {
                return Ok(());
            };
            let path = format!(
                "/api/me/progress/{}/remove-from-continue-listening",
                encode(&rec)
            );
            self.send(Method::Get, &path, &[], None).await.map(|_| ())
        })
    }

    /// `DELETE /api/me/progress/:record`: the progress is gone (finished
    /// too). An open session of it is dropped first.
    fn reset<'a>(&'a self, id: &'a str, _now_ms: u64) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            self.sessions
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(id);
            let Some(rec) = self.record(id).await? else {
                return Ok(());
            };
            let path = format!("/api/me/progress/{}", encode(&rec));
            match self.send(Method::Delete, &path, &[], None).await {
                Ok(_) | Err(SourceError::NotFound) => Ok(()),
                Err(e) => Err(e),
            }
        })
    }

    fn all(&self) -> BoxFuture<'_, Res<Vec<(String, MediaProgress)>>> {
        Box::pin(async move {
            let me: raw::Me = self.get("/api/me", &[]).await?;
            Ok(me.media_progress.iter().map(map::progress).collect())
        })
    }
}
