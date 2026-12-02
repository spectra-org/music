//! The daemon ↔ player link: line JSON over the player's Unix socket
//! (`$XDG_RUNTIME_DIR/spectra-player.sock`, or `<SPECTRA_SOCKET>-player`).
//! The daemon opens with `hello`; the player answers with its own `hello`.
//! On a version mismatch the daemon sends `quit` with `handover` (which every
//! version understands) and starts its own player, which resumes.
//!
//! Both sides work on channels of messages (`Conn`); a socket is one way to
//! carry them (`pump`), tests carry them in memory.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use spectra_music_core::model::{MediaProgress, MusicActionReq, MusicPlayerInfo, MusicTrack};
use spectra_rt::BoxFuture;
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::UnixStream;
use spectra_rt::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::http::Basic;
use crate::source::Covered;
use crate::subsonic::Creds;

/// Bumped on any change a peer of another version could misread.
pub const VERSION: u32 = 2;

/// The player's socket: beside `SPECTRA_SOCKET` when set (test instances
/// never meet the user's), else in the runtime dir.
pub fn socket_path(spectra_socket: Option<OsString>, runtime: Option<OsString>) -> Option<PathBuf> {
    match (spectra_socket, runtime) {
        (Some(s), _) if !s.is_empty() => {
            let mut s = s;
            s.push("-player");
            Some(s.into())
        }
        (_, Some(r)) if !r.is_empty() => Some(PathBuf::from(r).join("spectra-player.sock")),
        _ => None,
    }
}

/// The running executable: inode and change time of `/proc/self/exe`, so a
/// rebuilt or updated binary differs from the one an older process runs
/// (`spectra-org/shell/tools/dev --watch`). Empty when unknown (never a mismatch).
pub fn build_id() -> String {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self/exe")
        .map(|m| format!("{}-{}.{}", m.ino(), m.ctime(), m.ctime_nsec()))
        .unwrap_or_default()
}

mod wire;
pub use wire::{WireAccount, WireTrack};

/// Daemon → player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ToPlayer {
    /// First on every connection.
    Hello { v: u32 },
    /// The accounts (all of them, at connect and whenever they change).
    Accounts { list: Vec<WireAccount> },
    /// `[music.modes] sharing = "hidden"` applies: no track text or cover.
    Hidden { on: bool },
    /// A transport or queue action (`music` with its arguments); `done` answers.
    Act { id: u64, action: MusicActionReq },
    /// Replace the queue and play (`play` with resolved tracks).
    Play {
        id: u64,
        tracks: Vec<WireTrack>,
        start: usize,
        shuffle: Option<bool>,
    },
    /// Add to the queue (`queue_add` with resolved tracks).
    Add {
        id: u64,
        tracks: Vec<WireTrack>,
        next: bool,
    },
    /// The queue, answered by `queue`.
    Queue { id: u64 },
    /// A track's star changed.
    Starred { track: String, on: bool },
    /// A cover the player asked for is cached now.
    Cover { cover_id: String },
    /// `[music.autoplay]`, at connect: `enable` is the starting value
    /// (it overrides the toggle when it changed), `history` how many played
    /// tracks are not suggested again.
    Autoplay { enable: bool, history: u32 },
    /// `[music.spoken]`, at connect: smart rewind on resume.
    Spoken {
        smart_rewind: bool,
        rewind_max_s: u32,
    },
    /// Books and episodes whose provider progress moved elsewhere (another
    /// device), newer than the store's.
    ServerProgress { list: Vec<(String, MediaProgress)> },
    /// Autoplay suggestions for the player's `want_auto`.
    Auto { tracks: Vec<WireTrack> },
    /// The episode after `after` (`want_next`); none: the
    /// show is through or play next is off.
    Next {
        after: String,
        track: Option<WireTrack>,
    },
    /// Save and exit. `handover`: a new player takes over at once and
    /// carries on playing; else it comes back paused.
    Quit { handover: bool },
}

/// Player → daemon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum FromPlayer {
    /// `build`: which executable runs it (`build_id`); another one (a
    /// rebuild, an update) hands over like another version.
    Hello {
        v: u32,
        pid: u32,
        #[serde(default)]
        build: String,
    },
    /// `state.music.player` and `player_error` (mpv), on every change.
    State {
        player: Option<Box<MusicPlayerInfo>>,
        error: Option<String>,
        /// Autoplay is on; absent from older players.
        #[serde(default)]
        autoplay: Option<bool>,
    },
    /// Answers `act`, `play`, `add`.
    Done { id: u64, error: Option<String> },
    Queue {
        id: u64,
        tracks: Vec<WireTrack>,
        index: usize,
    },
    /// A book's or an episode's progress went to its provider: the store
    /// follows, so "continue listening" moves at once.
    Progress {
        id: String,
        progress: spectra_music_core::model::MediaProgress,
    },
    /// The playing track's cover is not cached (MPRIS art).
    WantCover { cover_id: String, item: String },
    /// A scrobble was submitted for a track of this album (the store follows;
    /// `track` absent from older players).
    Played {
        album: String,
        #[serde(default)]
        track: Option<String>,
    },
    /// Autoplay wants `count` suggestions like `seeds` (most recent first),
    /// none of `exclude`, not starting with `after`'s artist.
    WantAuto {
        seeds: Vec<WireTrack>,
        exclude: Vec<String>,
        after: Option<String>,
        count: usize,
    },
    /// A podcast episode plays with nothing after it: its
    /// show's next one, please.
    WantNext { after: String },
    /// MPRIS Raise.
    Raise,
    /// Someone else (`spectra music quit`) stopped the player: don't start
    /// it again until a playback action asks for it.
    Bye,
}

/// One connection as message channels.
pub struct Conn {
    pub tx: UnboundedSender<ToPlayer>,
    pub rx: UnboundedReceiver<FromPlayer>,
}

/// How the daemon reaches the player and starts it.
pub trait PlayerHost: Send + Sync {
    fn connect(&self) -> BoxFuture<'_, std::io::Result<Conn>>;
    /// Starts a player (detached: it outlives the daemon).
    fn spawn(&self) -> std::io::Result<()>;
}

pub fn line<T: Serialize>(m: &T) -> String {
    let mut s = serde_json::to_string(m).unwrap_or_default();
    s.push('\n');
    s
}

/// Carries `out` to the socket and its lines to `inc` until either side
/// ends. Lines that don't parse (another version) are skipped.
pub async fn pump<O: Serialize, I: for<'de> Deserialize<'de>>(
    stream: UnixStream,
    mut out: UnboundedReceiver<O>,
    inc: UnboundedSender<I>,
) {
    let mut lines = BufReader::new(stream.clone()).lines();
    let mut w = stream;
    loop {
        spectra_rt::select! {
            l = lines.next_line() => match l {
                Ok(Some(l)) => {
                    if let Ok(m) = serde_json::from_str::<I>(&l)
                        && inc.send(m).is_err()
                    {
                        return;
                    }
                }
                _ => return,
            },
            m = out.recv() => match m {
                Some(m) => {
                    if w.write_all(line(&m).as_bytes()).await.is_err() {
                        return;
                    }
                }
                None => {
                    let _ = w.flush().await;
                    return;
                }
            },
        }
    }
}

/// The player on its socket; `spawn` starts a new one.
pub struct SocketHost {
    pub socket: PathBuf,
    pub spawn: Box<dyn Fn() -> std::io::Result<()> + Send + Sync>,
}

impl PlayerHost for SocketHost {
    fn connect(&self) -> BoxFuture<'_, std::io::Result<Conn>> {
        Box::pin(async move {
            let s = UnixStream::connect(&self.socket).await?;
            let (tx, out) = mpsc::unbounded_channel();
            let (inc, rx) = mpsc::unbounded_channel();
            spectra_rt::spawn(pump::<ToPlayer, FromPlayer>(s, out, inc));
            Ok(Conn { tx, rx })
        })
    }

    fn spawn(&self) -> std::io::Result<()> {
        (self.spawn)()
    }
}

/// `spectra music quit`: asks the player on `socket` to stop and waits
/// until it is gone (5 s at most). `Ok(false)`: none was running.
pub async fn quit(socket: &std::path::Path) -> std::io::Result<bool> {
    let Ok(mut s) = UnixStream::connect(socket).await else {
        return Ok(false);
    };
    s.write_all(line(&ToPlayer::Quit { handover: false }).as_bytes())
        .await?;
    let mut lines = BufReader::new(s).lines();
    let gone = spectra_rt::time::timeout(std::time::Duration::from_secs(5), async {
        while let Ok(Some(_)) = lines.next_line().await {}
    })
    .await;
    match gone {
        Ok(()) => Ok(true),
        Err(_) => Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "the player did not stop within 5 s",
        )),
    }
}

#[cfg(test)]
mod tests;
