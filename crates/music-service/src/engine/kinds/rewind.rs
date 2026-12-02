//! Smart rewind (podcasts and audiobooks): resuming after a pause starts a
//! little earlier, more the longer the pause was, so the listener finds the
//! thread again. A blend of what audiobook players do (BookPlayer: up to
//! 30 s over a curve; the Audiobookshelf app: 0 / 3 / 10 / 20 / 30 s in
//! steps): smooth over the pause's logarithm, capped by `rewind_max_s`.
//! Never back into the chapter before, never below 0.

use spectra_music_core::model::MediaChapter;

/// (paused seconds, rewind seconds); between two points the rewind follows
/// the pause's logarithm, past the last it stays.
const CURVE: [(f64, f64); 6] = [
    (5.0, 0.0),
    (10.0, 1.0),
    (60.0, 5.0),
    (600.0, 10.0),
    (3600.0, 20.0),
    (21_600.0, 30.0),
];

/// Less than this to go back: no seek.
const MIN_SEEK_S: f64 = 0.1;

/// `[music.spoken] smart_rewind`, `rewind_max_s`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rewind {
    pub on: bool,
    pub max_s: f64,
}

impl Default for Rewind {
    fn default() -> Self {
        Self {
            on: true,
            max_s: 30.0,
        }
    }
}

impl Rewind {
    /// Seconds to go back after a pause of `paused_ms`.
    pub fn amount(&self, paused_ms: u64) -> f64 {
        if !self.on {
            return 0.0;
        }
        let t = paused_ms as f64 / 1000.0;
        let (first, last) = (CURVE[0], CURVE[CURVE.len() - 1]);
        let a = if t <= first.0 {
            first.1
        } else if t >= last.0 {
            last.1
        } else {
            let i = CURVE.iter().position(|p| t <= p.0).unwrap_or(1);
            let ((x0, v0), (x1, v1)) = (CURVE[i - 1], CURVE[i]);
            let f = (t.ln() - x0.ln()) / (x1.ln() - x0.ln());
            v0 + (v1 - v0) * f
        };
        ((a * 10.0).round() / 10.0).min(self.max_s.max(0.0))
    }

    /// Where to resume from `position` after `paused_ms`; `None`: where it
    /// is. Not before the start of the chapter `position` is in.
    pub fn resume_at(
        &self,
        position: f64,
        paused_ms: u64,
        chapters: &[MediaChapter],
    ) -> Option<f64> {
        let back = self.amount(paused_ms);
        if back <= 0.0 {
            return None;
        }
        let floor = chapters
            .iter()
            .rev()
            .find(|c| position >= c.start)
            .map_or(0.0, |c| c.start)
            .max(0.0);
        let to = (position - back).max(floor);
        (position - to >= MIN_SEEK_S).then_some(to)
    }
}
