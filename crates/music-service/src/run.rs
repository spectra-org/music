//! The daemon side of the module: network work runs in spawned
//! tasks that report over a channel; the loop owns the connection, the
//! library store and the covers, answers requests and publishes
//! `state.music`. Playback (queue, mpv, MPRIS, scrobbles) is the player
//! process's (`engine.rs`); this loop starts it, reaches it over the link
//! (`link.rs`) and mirrors its state.
//!
//! Privacy: titles, artists and album names never go to the log; while
//! `[music.modes] sharing = "hidden"` applies, the state and MPRIS carry no
//! track text or cover.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::hub::{Bus, Event};
use spectra_music_core::model::{
    MusicActionReq, MusicCover, MusicDone, MusicEntry, MusicInfo, MusicItem, MusicLibraryInfo,
    MusicListReq, MusicLyrics, MusicPlayerInfo, MusicReply, MusicRequest, MusicResult,
    MusicServerInfo, MusicTrack,
};
use spectra_rt::sync::broadcast::error::RecvError;
use spectra_rt::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use spectra_rt::time::Instant;
use spectra_secret::{PasswordError, SecretStore, resolve};

use crate::config::{Account, Config, Handover, Privacy, ProxyAuth, Shelf};
use crate::covers;
use crate::http::{Basic, Transport};
use crate::library::{Library, Stats};
use crate::link::{self, FromPlayer, PlayerHost, ToPlayer, WireAccount, WireTrack};
use crate::lyrics::{self, fetch, serve::Serve};
use crate::source::{
    AlbumSort, Covered, Covers, Fixed, Fleet, MusicLibrary, Provider, Scoped, ServerInfo,
    SourceError, StarKind, Stars, SyncAlbum, Track,
};
use crate::subsonic::{Creds, Salt, Subsonic};
use spectra_music_core::model::MusicAccountInfo;
use spectra_music_core::provider::ids::Scope;

mod accounts;
mod actions;
mod autoplay;
mod connect;
mod cover_fetch;
mod event_loop;
mod explicit;
mod jobs;
mod listening;
mod lists;
mod login;
mod lyrics_lookup;
mod player;
mod player_link;
mod progress_follow;
mod requests;
mod series_order;
mod spoken_actions;
mod spoken_groups;
mod spoken_lists;
mod state;
mod sync;

pub use accounts::soft_change;
pub use event_loop::run;
use jobs::{Entry, Job, Listing, entry, list_job, shelf_sort, track_entry};
pub use login::{abs_tokens, login, open, provider, subsonic};
pub(crate) use player_link::hand_over;
use player_link::{link_id, link_loop, stop_player};

const RETRY_FIRST_S: u64 = 30;
const RETRY_MAX_S: u64 = 300;
/// A refused login is tried again on a request, at most this often.
const REFUSED_RETRY: Duration = Duration::from_secs(30);
const SHELF_SIZE: u32 = 20;
const SEARCH_COUNT: u32 = 20;
const MAX_PAGE: u32 = 500;
const COVER_JOBS: usize = 6;
const TRACK_CACHE: usize = 5000;
const MAX_ITEMS: usize = 5000;
/// Albums per library listing page.
const SYNC_PAGE: u32 = 500;
/// `getAlbum` calls at once during a sync.
const SYNC_JOBS: usize = 4;
/// A restart this soon after a sync answers from the store without syncing.
const SYNC_FRESH_MS: u64 = 5 * 60_000;
/// A failed cover fetch is not tried again for this long.
const COVER_RETRY: Duration = Duration::from_secs(600);
/// Covers fetched ahead after a sync: the home shelves and the first
/// Albums page (the shell's page size).
const PREFETCH_PAGE: u32 = 60;
/// Requests for a player that is not up yet wait this long.
const BACKLOG_WAIT: Duration = Duration::from_secs(10);
/// Player starts: the first at once, then backing off to this.
const SPAWN_FIRST: Duration = Duration::from_secs(1);
const SPAWN_MAX: Duration = Duration::from_secs(30);
/// A connection that lived this long resets the start backoff.
const LIVED: Duration = Duration::from_secs(10);

/// Unix milliseconds.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

pub fn system_clock() -> Clock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    })
}

pub struct Deps {
    pub transport: Transport,
    pub secrets: Arc<dyn SecretStore>,
    /// Where the player process is.
    pub host: Arc<dyn PlayerHost>,
    pub clock: Clock,
    pub salt: Salt,
    /// Used instead of Subsonic clients from the accounts (tests).
    pub source: Option<Fixed>,
    /// LRCLIB's address (`SPECTRA_LRCLIB_URL` for live checks).
    pub lrclib: String,
}

/// Why connecting or a request failed: kinds only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    Password(PasswordError),
    Source(SourceError),
    /// The store can't answer and the server is not there: why.
    Unavailable(&'static str),
    /// The library store failed (logged).
    Store,
}

impl Fail {
    pub fn kind(&self) -> &'static str {
        match self {
            Fail::Password(p) => p.kind(),
            Fail::Source(s) => s.kind(),
            Fail::Unavailable(k) => k,
            Fail::Store => "store",
        }
    }

    fn offline(&self) -> bool {
        matches!(self, Fail::Source(s) if s.offline())
    }
}

impl From<SourceError> for Fail {
    fn from(e: SourceError) -> Self {
        Fail::Source(e)
    }
}

// Each message is moved once through the channel; boxing would only add noise.
#[allow(clippy::large_enum_variant)]
enum Msg {
    /// Every account tried: the fleet of those that answer, and each
    /// account's state.
    Connected {
        r: Result<(Arc<Fleet>, ServerInfo), Fail>,
        accounts: Vec<MusicAccountInfo>,
    },
    Listed {
        id: u64,
        req: MusicListReq,
        r: Result<Listing, Fail>,
    },
    /// Tracks for a play or queue action are known.
    Resolved {
        id: u64,
        a: MusicActionReq,
        r: Result<Vec<Track>, Fail>,
    },
    /// `continue_hide` or `progress_reset` went to the provider.
    ProgressEdited {
        id: u64,
        req: Option<String>,
        edit: listening::Edit,
        r: Result<(), Fail>,
    },
    /// Every account's progress as the provider has it now.
    ServerProgress {
        list: Vec<(String, spectra_music_core::model::MediaProgress)>,
    },
    /// `series_save` went to the provider.
    SeriesSaved {
        id: u64,
        req: Option<String>,
        r: Result<(), Fail>,
    },
    /// `mark_played` went to the provider.
    Marked {
        id: u64,
        req: Option<String>,
        target: String,
        progress: spectra_music_core::model::MediaProgress,
        r: Result<(), Fail>,
    },
    Starred {
        id: u64,
        req: Option<String>,
        target: String,
        kind: StarKind,
        on: bool,
        r: Result<(), Fail>,
    },
    /// `ok`: Some(true) stored, Some(false) an image the shell can't show,
    /// None the fetch failed (tried again after `COVER_RETRY`).
    Cover {
        cover_id: String,
        ok: Option<bool>,
    },
    /// A library sync: the counts so far.
    SyncProgress(Stats),
    /// One account's sync: its phase and progress.
    AccountSync {
        account: String,
        phase: &'static str,
        done: u32,
        total: u32,
    },
    /// One account's sync ended.
    AccountSynced {
        account: String,
        took_ms: u64,
        r: Result<(), &'static str>,
    },
    /// A sign-in: the browser address to open, and how it ended.
    SignInUrl {
        round: u64,
        url: String,
        redirect: String,
    },
    SignedIn {
        round: u64,
        r: accounts::signin::Outcome,
    },
    /// Signed out: every account tried again.
    Reconnect,
    /// The keyring unlocked: connect again.
    KeyringUnlocked,
    /// A connection test ended.
    Checked {
        round: u64,
        check: spectra_music_core::model::MusicAccountCheck,
    },
    Synced {
        r: Result<Stats, Fail>,
    },
    /// The accounts' secrets are resolved: for the player.
    Creds(Vec<WireAccount>),
    /// Connected to the player.
    LinkUp(UnboundedSender<ToPlayer>),
    Player(FromPlayer),
    /// Autoplay suggestions are chosen.
    Suggested(Vec<Track>),
    LinkDown,
    /// A lyrics lookup ended: the lyrics, none, or why not.
    Lyrics {
        track: String,
        r: Result<Option<MusicLyrics>, &'static str>,
    },
}

/// The player link.
enum Link {
    Down,
    /// Connected, waiting for the player's hello.
    Hello(UnboundedSender<ToPlayer>),
    Up(UnboundedSender<ToPlayer>),
}

/// What the player's answer with this link id is for.
// Kept in a small map while waiting; boxing would only add noise.
#[allow(clippy::large_enum_variant)]
enum Pending {
    Action { id: u64, req: Option<String> },
    Queue { id: u64, req: MusicListReq },
}

struct Worker {
    cfg: Config,
    accounts: Vec<Account>,
    /// Each account's state (`state.music.accounts`).
    account_info: Vec<MusicAccountInfo>,
    deps: Deps,
    covers_dir: PathBuf,
    tx: UnboundedSender<Msg>,
    source: Option<Arc<Fleet>>,
    status: &'static str,
    error: Option<&'static str>,
    server: Option<MusicServerInfo>,
    connecting: bool,
    /// A watcher waits for the keyring to unlock.
    keyring_wait: bool,
    failures: u32,
    retry_at: Option<Instant>,
    refused_at: Option<Instant>,
    tracks: HashMap<String, Track>,
    cover_wait: HashMap<String, Vec<String>>,
    /// Covers asked for by a reply (first) and fetched ahead (after).
    cover_queue: VecDeque<String>,
    cover_prefetch: VecDeque<String>,
    /// Queued or being fetched.
    cover_busy: HashSet<String>,
    cover_jobs: usize,
    /// Cover ids whose image the shell can't show (WebP etc.); also kept
    /// on disk as `.none` markers.
    no_cover: HashSet<String>,
    /// Failed fetches and when (not tried again for `COVER_RETRY`).
    cover_failed: HashMap<String, Instant>,
    /// Files touched (marked used) this run.
    cover_touched: HashSet<String>,
    /// The library store and what it holds.
    lib: Arc<Mutex<Library>>,
    lib_stats: Stats,
    lib_status: &'static str,
    syncing: bool,
    /// A sync to run once connected (or after the running one); `true`:
    /// asked for, so it covers accounts whose automatic sync is paused.
    sync_wanted: Option<bool>,
    /// The next sync fetches every album's and show's tracks again
    /// (`sync --full`), not only what changed.
    refetch: bool,
    next_sync: Option<Instant>,
    /// The next read of the provider's progress (progress_follow.rs); the
    /// last one; one is under way.
    progress_at: Option<Instant>,
    progress_read: Option<Instant>,
    progress_reading: bool,
    /// Orders the home `random` shelf (new each sync); `random_seed` the
    /// Albums random pages (new at each first page).
    home_seed: u64,
    random_seed: u64,
    /// A host says a screen is shared (the Spectra daemon, from its
    /// sharing mode and share hold).
    sharing: bool,
    last_info: Option<MusicInfo>,
    // ---- the player ----
    creds: Vec<WireAccount>,
    link: Link,
    /// Requests waiting for the player to come up, since when.
    backlog: Vec<ToPlayer>,
    backlog_at: Option<Instant>,
    pending: HashMap<u64, Pending>,
    next_id: u64,
    /// What the player last said (`state.music.player`, `player_error`).
    player: Option<MusicPlayerInfo>,
    player_error: Option<String>,
    hidden_sent: Option<bool>,
    /// The player says autoplay is on; `None` before it said.
    autoplay_on: Option<bool>,
    /// Covers the player asked for (MPRIS art): told when cached.
    player_covers: HashSet<String>,
    /// The link may start a player (false after `spectra music quit` until
    /// a playback request).
    may_spawn: Arc<AtomicBool>,
    wake: UnboundedSender<()>,
    link_task: Option<spectra_rt::JoinHandle<()>>,
    /// Lyrics lookups and who waits for them.
    lyrics: Serve,
    /// The explicit filter: shown now, kept in `filters_path`.
    explicit_shown: bool,
    filters_path: PathBuf,
    /// Each show's episode order, kept here.
    podcasts_path: PathBuf,
    /// Series orders set by hand, kept here.
    series_order_path: PathBuf,
    /// What passes it (`state.music.spoken`), and a revision for lists.
    spoken: crate::library::spoken::SpokenCounts,
    spoken_rev: u64,
    // ---- the accounts manager ----
    /// Every account (also those off) with what the app changed, and the
    /// file those changes are kept in.
    catalog: Vec<spectra_music_core::config::overlay::Entry>,
    overlay_path: PathBuf,
    /// Each account's sync and what the store holds of it.
    acc_sync: HashMap<String, spectra_music_core::model::MusicAccountSync>,
    acc_counts: HashMap<String, spectra_music_core::model::MusicAccountCounts>,
    /// The accounts the wanted sync covers (`None`: by the kind of sync).
    sync_only: Option<Vec<String>>,
    sync_task: Option<spectra_rt::JoinHandle<()>>,
    /// A sign-in running for the app, and the last one's number.
    signin: Option<accounts::signin::SignInRun>,
    signin_gen: u64,
    /// Connect again once the running attempt is done (a sign-in came in).
    reconnect_after: bool,
    /// The last connection test (`state.music.check`) and its number.
    check: Option<spectra_music_core::model::MusicAccountCheck>,
    check_round: u64,
}

impl Worker {
    fn hidden(&self) -> bool {
        self.cfg.modes.sharing == Privacy::Hidden && self.sharing
    }

    fn now(&self) -> u64 {
        (self.deps.clock)()
    }
}

/// Stopped (a config reload, the daemon going down): the player goes on.
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(t) = self.link_task.take() {
            t.abort();
        }
    }
}
