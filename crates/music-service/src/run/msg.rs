//! The worker's inbox: what its tasks and the player link send it.

use super::*;

// Each message is moved once through the channel; boxing would only add noise.
#[allow(clippy::large_enum_variant)]
pub(super) enum Msg {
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
pub(super) enum Link {
    Down,
    /// Connected, waiting for the player's hello.
    Hello(UnboundedSender<ToPlayer>),
    Up(UnboundedSender<ToPlayer>),
}

/// What the player's answer with this link id is for.
// Kept in a small map while waiting; boxing would only add noise.
#[allow(clippy::large_enum_variant)]
pub(super) enum Pending {
    Action { id: u64, req: Option<String> },
    Queue { id: u64, req: MusicListReq },
}
