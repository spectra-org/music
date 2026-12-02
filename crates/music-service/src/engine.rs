//! The player: owns the queue, mpv, MPRIS,
//! scrobbles and `music/player.json`. The library side
//! talks to it over the link (`link.rs`): it hands over credentials and
//! resolved tracks and gets the player's state back.
//!
//! Privacy: titles, artists and album names never go to the log; while the
//! daemon says `hidden`, the state and MPRIS carry no track text or cover.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use spectra_music_core::model::{MusicActionReq, MusicPlayerInfo, MusicTrack};
use spectra_rt::JoinSet;
use spectra_rt::net::UnixStream;
use spectra_rt::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use spectra_rt::time::Instant;

use crate::covers;
use crate::http::Transport;
use crate::link::{self, FromPlayer, ToPlayer, WireAccount, WireTrack};
use crate::mpris::{self, Mpris};
use crate::player::{Media, Player, PlayerCmd, PlayerEvent, PlayerFail, Setup};
use crate::queue::{Queue, Repeat};
use crate::run::Clock;
use crate::source::{Fixed, Fleet, Scoped, Scrobbles, Streams, Track};
use crate::subsonic::{Salt, Subsonic};

mod account;
mod actions;
mod autoplay;
mod conns;
mod handover;
pub mod kinds;
mod persist;
mod play_next;
mod playback;
mod publish;
mod resume;
mod scrobble;
mod socket;
mod spoken;
pub(crate) use handover::Linger;
pub use persist::{IDS, Saved, load_raw, load_saved, scope_saved};
use scrobble::Scrobble;
pub use socket::{Bound, Release, claim, serve};

/// `prev` restarts the track after this many seconds.
const PREV_RESTARTS_S: f64 = 3.0;
/// A position this far from where it should be is a jump (published).
const JUMP_S: f64 = 1.5;
/// A handover saved this recently while playing: the next player carries on.
pub const CARRY_ON_MS: u64 = 15_000;
/// While playing, the position is saved at least this often (a crash loses
/// at most this much).
pub const SAVE_EVERY_MS: u64 = 5_000;

/// Where MPRIS goes.
#[derive(Clone)]
pub enum MprisMode {
    /// The session bus, as `org.mpris.MediaPlayer2.spectra`.
    Session,
    /// A given connection (tests: p2p), no well-known name.
    Connection(zbus::Connection),
    Off,
}

#[derive(Clone)]
pub struct Deps {
    pub transport: Transport,
    pub player: Arc<dyn Player>,
    pub mpris: MprisMode,
    pub clock: Clock,
    pub salt: Salt,
    /// Used instead of Subsonic clients from the accounts (tests).
    pub source: Option<Fixed>,
}

/// What reaches the player's loop from its connections.
pub enum In {
    Open(u64, UnboundedSender<FromPlayer>),
    Line(u64, Box<ToPlayer>),
    Closed(u64),
}

struct Engine {
    deps: Deps,
    dir: PathBuf,
    covers_dir: PathBuf,
    /// Every account and the fleet of their providers.
    accounts: Vec<WireAccount>,
    source: Option<Arc<Fleet>>,
    events_tx: UnboundedSender<PlayerEvent>,
    queue: Queue,
    player: Option<UnboundedSender<PlayerCmd>>,
    /// The headers and output rate mpv was started with.
    player_setup: (Vec<String>, u32),
    /// mpv is not running (missing, no IPC, crashed); it is retried.
    player_error: Option<PlayerFail>,
    /// What to load once mpv is back: play or paused, from where.
    resume: Option<(bool, f64)>,
    /// A track is in mpv (not idle).
    loaded: bool,
    playing: bool,
    position: f64,
    duration: f64,
    volume: u8,
    /// The published position and when it was true (unix ms).
    anchor: (f64, u64),
    scrobble: Option<Scrobble>,
    /// A restored queue: where to start when play comes.
    restore_at: Option<f64>,
    /// Restored right after a handover while playing: play once the account
    /// is in.
    carry_on: bool,
    /// What the last save held: queue rev, index, playing; and when.
    saved: (u64, usize, bool),
    saved_ms: u64,
    /// The final save is done (quit, shutdown).
    closed: bool,
    hidden: bool,
    mpris: Option<Mpris>,
    seeked: Option<i64>,
    /// The entry a `Load` was sent for, until it starts.
    pending_load: Option<u64>,
    conns: HashMap<u64, UnboundedSender<FromPlayer>>,
    /// The connection that said hello with our version (the daemon).
    daemon: Option<u64>,
    /// Connections of another link version: only `quit` is taken from them.
    foreign: HashSet<u64>,
    last_sent: Option<(Option<MusicPlayerInfo>, Option<String>, bool)>,
    asked_cover: Option<String>,
    quit: bool,
    // ---- handover without a gap (handover.rs) ----
    /// Quit with a handover while playing: mpv plays on after the loop.
    linger: bool,
    /// Taking over from a lingering player: where it was saved (seconds,
    /// unix ms); `preloading` once the paused load is sent.
    preload: Option<(f64, u64)>,
    preloading: bool,
    /// Autoplay (autoplay.rs).
    auto: autoplay::Auto,
    /// Queues of another kind kept aside (kinds/switch.rs).
    stash: kinds::switch::Stash,
    /// Podcasts and audiobooks: sessions and progress (spoken.rs).
    spoken: spoken::Spoken,
    open_tx: UnboundedSender<spoken::OpenDone>,
    fresh_tx: UnboundedSender<resume::Checked>,
}

impl Engine {
    fn now(&self) -> u64 {
        (self.deps.clock)()
    }

    fn position_now(&self) -> f64 {
        let (p, at) = self.anchor;
        if !(self.loaded && self.playing) {
            return p;
        }
        let p = p + self.now().saturating_sub(at) as f64 / 1000.0;
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }

    fn set_anchor(&mut self, p: f64) {
        self.anchor = (p.max(0.0), self.now());
    }

    /// The rules of what plays now (music when nothing does).
    fn rules(&self) -> kinds::Rules {
        kinds::Rules::of(kinds::switch::queue_kind(&self.queue))
    }

    fn is_playing(&self) -> bool {
        (self.loaded && self.playing) || self.resume.is_some_and(|r| r.0)
    }

    fn to_daemon(&self, m: FromPlayer) {
        if let Some(tx) = self.daemon.and_then(|d| self.conns.get(&d)) {
            let _ = tx.send(m);
        }
    }
}

/// The player's loop on `inbox` until `quit` or `shutdown` (SIGTERM etc.,
/// saved like a crash: back paused). `dir` is `<state>/music`.
pub async fn run(
    deps: Deps,
    dir: PathBuf,
    inbox: UnboundedReceiver<In>,
    shutdown: impl Future<Output = ()>,
) -> anyhow::Result<()> {
    if let Some(l) = run_engine(deps, dir, inbox, shutdown).await? {
        l.wait().await;
    }
    Ok(())
}

/// `run` without the lingering: a handover while playing returns the mpv
/// that plays on.
pub(crate) async fn run_engine(
    deps: Deps,
    dir: PathBuf,
    mut inbox: UnboundedReceiver<In>,
    shutdown: impl Future<Output = ()>,
) -> anyhow::Result<Option<Linger>> {
    let (events_tx, mut events) = mpsc::unbounded_channel::<PlayerEvent>();
    let (mpris_tx, mut mpris_rx) = mpsc::unbounded_channel::<mpris::Cmd>();
    let (open_tx, mut open_rx) = mpsc::unbounded_channel::<spoken::OpenDone>();
    let (fresh_tx, mut fresh_rx) = mpsc::unbounded_channel::<resume::Checked>();
    let saved = load_saved(&dir);
    let mut queue = Queue::seeded();
    queue.repeat = Repeat::parse(&saved.repeat).unwrap_or_default();
    let restored = !saved.queue.is_empty();
    if restored {
        let tracks = saved.queue.into_iter().map(WireTrack::into_track).collect();
        queue.restore(tracks, saved.index, saved.shuffle);
    } else {
        queue.set_shuffle(saved.shuffle);
    }
    let mpris = match &deps.mpris {
        MprisMode::Session => Mpris::session(mpris_tx).await,
        MprisMode::Connection(c) => Mpris::serve(c.clone(), mpris_tx).await.ok(),
        MprisMode::Off => None,
    };
    let now = (deps.clock)();
    let carry_on = restored
        && saved.playing
        && saved.handover
        && now.saturating_sub(saved.saved_at) < CARRY_ON_MS;
    let mut w = Engine {
        covers_dir: dir.join("covers"),
        dir,
        deps,
        accounts: Vec::new(),
        source: None,
        events_tx,
        queue,
        player: None,
        player_setup: (Vec::new(), 0),
        player_error: None,
        resume: None,
        loaded: false,
        playing: false,
        position: saved.position,
        duration: 0.0,
        volume: saved.volume.min(100),
        anchor: (saved.position.max(0.0), now),
        scrobble: None,
        restore_at: restored.then_some(saved.position.max(0.0)),
        carry_on,
        saved: (0, 0, false),
        saved_ms: now,
        closed: false,
        hidden: false,
        mpris,
        seeked: None,
        pending_load: None,
        conns: HashMap::new(),
        daemon: None,
        foreign: HashSet::new(),
        last_sent: None,
        asked_cover: None,
        quit: false,
        linger: false,
        preload: None,
        preloading: false,
        auto: autoplay::Auto {
            on: saved.autoplay.unwrap_or(true),
            cfg: saved.autoplay_cfg,
            history: 50,
            played: saved.played.into(),
            skips: saved.skips,
            ..Default::default()
        },
        stash: saved.stash,
        spoken: Default::default(),
        open_tx,
        fresh_tx,
    };
    w.saved = (w.queue.rev(), w.queue.index(), carry_on);
    if restored && !carry_on {
        // Back paused: smart rewind counts from the pause (or the last save
        // before a crash).
        let at = saved.paused_at.unwrap_or(saved.saved_at);
        w.spoken.local_at = at;
        w.spoken.paused_at = (at > 0).then_some(at);
    }
    if carry_on && handover::waiting(&w.dir) {
        w.preload = Some((saved.position, saved.saved_at));
    } else {
        handover::release(&w.dir);
    }
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        w.maybe_report();
        w.want_auto();
        w.want_next();
        w.publish().await;
        w.maybe_save();
        if w.quit {
            let linger = w.linger.then(|| w.player.take()).flatten();
            return Ok(linger.map(|player| Linger {
                dir: w.dir.clone(),
                player,
                events,
            }));
        }
        let due = w.scrobble.as_ref().and_then(Scrobble::due);
        let playing = w.is_playing();
        spectra_rt::select! {
            m = inbox.recv() => match m {
                Some(i) => w.on_in(i),
                None => return Ok(None),
            },
            Some(e) = events.recv() => w.on_player(e),
            Some(c) = mpris_rx.recv() => w.on_mpris(c),
            Some(d) = open_rx.recv() => w.on_opened(d),
            Some(c) = fresh_rx.recv() => w.on_checked(c),
            () = sleep_until(due), if due.is_some() => w.scrobble_due(),
            () = spectra_rt::time::sleep(Duration::from_millis(SAVE_EVERY_MS)), if playing => {}
            () = &mut shutdown => {
                eprintln!("music: player: stopping");
                w.save_final(false);
                return Ok(None);
            }
        }
    }
}

async fn sleep_until(t: Option<Instant>) {
    match t {
        Some(t) => spectra_rt::time::sleep(t.saturating_duration_since(Instant::now())).await,
        None => std::future::pending().await,
    }
}
