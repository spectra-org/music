//! `Player`: what plays the audio. `Mpv`: a child process
//! controlled over its JSON IPC socket; the daemon owns the queue and hands
//! it the current track and the next one (for gapless).

use std::fmt;

use spectra_rt::sync::mpsc::UnboundedSender;

mod fake;
mod mpv;

pub use fake::FakePlayer;
pub use mpv::{Mpv, mpv_args};

/// A track to play. `token` comes back in `Started`.
#[derive(Clone, PartialEq)]
pub struct Media {
    pub token: u64,
    /// Carries credentials: never logged (`Debug` hides it).
    pub url: String,
    /// Seconds to start at.
    pub start: f64,
}

impl fmt::Debug for Media {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Media({}, <url>, {})", self.token, self.start)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerCmd {
    /// Play `media` now (replacing anything), `next` queued after it.
    Load {
        media: Media,
        next: Option<Media>,
        paused: bool,
    },
    /// What follows the current track.
    SetNext(Option<Media>),
    Pause(bool),
    Seek(f64),
    Volume(u8),
    Stop,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEvent {
    /// Running (again): the module loads what should play.
    Ready,
    /// The track with this token began (also a gapless switch to the next).
    Started(u64),
    Position(f64),
    Duration(f64),
    Paused(bool),
    /// Nothing left to play.
    Idle,
    /// The track with this token could not be played.
    Failed(u64),
    /// The player is gone (missing or crashed); it is restarted.
    Died(PlayerFail),
    /// Playback (re)starts after a load or a seek: the stream is ready, also
    /// when paused (mpv `playback-restart`).
    Restarted,
}

/// Why the player is not running (`state.music.player_error`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerFail {
    /// The binary is not on PATH.
    NotFound,
    /// It could not be started for another reason.
    Start,
    /// It started but never opened its IPC socket.
    NoIpc,
    /// It ran and stopped.
    Crashed,
}

impl PlayerFail {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::Start => "start",
            Self::NoIpc => "no_ipc",
            Self::Crashed => "crashed",
        }
    }
}

/// What a player starts with. A change to `headers` or `audio_rate` starts
/// it again (at the next load when idle).
#[derive(Clone, Default, PartialEq)]
pub struct Setup {
    /// HTTP headers for every stream request (secret: `Debug` hides them).
    pub headers: Vec<String>,
    pub volume: u8,
    /// `[music] audio_rate`: 0 follows each file, else the fixed output rate.
    pub audio_rate: u32,
}

impl fmt::Debug for Setup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Setup({} headers, volume {}, audio_rate {})",
            self.headers.len(),
            self.volume,
            self.audio_rate
        )
    }
}

pub trait Player: Send + Sync {
    /// Starts the engine; commands go to the returned sender (dropping it
    /// stops the engine), events come on `events`.
    fn start(
        &self,
        setup: Setup,
        events: UnboundedSender<PlayerEvent>,
    ) -> UnboundedSender<PlayerCmd>;
}

#[cfg(test)]
mod gap_probe;

#[cfg(test)]
mod tests;
