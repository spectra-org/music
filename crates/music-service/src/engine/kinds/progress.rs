//! Progress reports to the provider (podcasts and audiobooks): every
//! `progress_every_ms` while playing, and at once on pause, stop and seek;
//! never for music. Sends go through the provider's `Progress` part.

use spectra_music_core::model::{MediaKind, MediaProgress};

use super::Rules;
use crate::source::{Progress, Res};

/// When the next report is due.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reporter {
    last_ms: Option<u64>,
}

impl Reporter {
    /// A periodic report is due now (`playing`), for a kind that reports.
    pub fn due(&self, kind: MediaKind, playing: bool, now_ms: u64) -> bool {
        let Some(every) = Rules::of(kind).progress_every_ms else {
            return false;
        };
        playing
            && self
                .last_ms
                .is_none_or(|t| now_ms.saturating_sub(t) >= every)
    }

    /// A pause, stop or seek: reported at once (for a kind that reports).
    pub fn at_once(kind: MediaKind) -> bool {
        Rules::of(kind).progress_every_ms.is_some()
    }

    pub fn sent(&mut self, now_ms: u64) {
        self.last_ms = Some(now_ms);
    }
}

/// The progress of `id` at `position` of `duration` seconds.
pub fn snapshot(position: f64, duration: f64, now_ms: u64) -> MediaProgress {
    let finished = duration > 0.0 && position >= duration - 1.0;
    MediaProgress {
        position: position.max(0.0),
        duration: duration.max(0.0),
        finished,
        updated: now_ms,
        hidden: false,
    }
}

/// Sends it (the provider's part; one without progress sync: nothing).
pub async fn send(p: Option<&dyn Progress>, id: &str, pr: &MediaProgress) -> Res<()> {
    match p {
        Some(p) => p.report(id, pr).await,
        None => Ok(()),
    }
}

/// Of two progresses (this device, the provider), the newer one wins.
pub fn newest(
    local: Option<MediaProgress>,
    remote: Option<MediaProgress>,
) -> Option<MediaProgress> {
    match (local, remote) {
        (Some(l), Some(r)) => Some(if r.updated > l.updated { r } else { l }),
        (l, r) => l.or(r),
    }
}
