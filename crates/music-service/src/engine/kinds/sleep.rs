//! The sleep timer (podcasts and audiobooks): after some minutes, or
//! at the end of the current chapter.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sleep {
    /// Pause at this unix ms.
    At(u64),
    /// Pause when the chapter that plays now ends (its end, seconds).
    ChapterEnd(f64),
}

impl Sleep {
    pub fn after_minutes(now_ms: u64, minutes: u32) -> Self {
        Self::At(now_ms + minutes as u64 * 60_000)
    }

    /// Time to pause: the clock passed `At`, or the position the chapter end.
    pub fn due(&self, now_ms: u64, position: f64) -> bool {
        match *self {
            Self::At(t) => now_ms >= t,
            Self::ChapterEnd(end) => position >= end,
        }
    }
}
