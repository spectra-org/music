//! `state.music`: `MusicInfo` and its parts: the own player, the
//! library store, the lyrics and search settings.

use serde::{Deserialize, Serialize};

use super::{MusicAccountInfo, MusicLayoutInfo, MusicServerInfo, MusicTrack};

/// The own player (`state.music.player`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MusicPlayerInfo {
    pub playing: bool,
    /// Seconds into the track at unix-ms `position_at`.
    pub position: f64,
    pub position_at: u64,
    /// Seconds (0 while unknown).
    pub duration: f64,
    /// mpv's volume 0-100, not the system's.
    pub volume: u8,
    pub shuffle: bool,
    /// `off`, `all` or `one`.
    pub repeat: String,
    /// Bumps on every queue change.
    pub queue_rev: u64,
    /// The current entry in the queue.
    pub index: usize,
    /// How many entries the queue has.
    pub count: usize,
    pub track: MusicTrack,
}

/// `state.music.library`: the local library store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicLibraryInfo {
    /// `never` (nothing stored yet), `syncing`, `ok`, `offline` (the last
    /// sync could not reach the server) or `error`.
    pub status: String,
    /// The last complete sync (unix ms).
    pub synced_at: Option<u64>,
    pub albums: u32,
    pub artists: u32,
    pub tracks: u32,
}

impl Default for MusicLibraryInfo {
    fn default() -> Self {
        Self {
            status: "never".into(),
            synced_at: None,
            albums: 0,
            artists: 0,
            tracks: 0,
        }
    }
}

/// `state.music.lyrics`: the `[music.lyrics]` settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicLyricsInfo {
    pub enable: bool,
    /// LRCLIB is asked too.
    pub online: bool,
    /// `cover`, `full` or `strip`.
    pub look: String,
    /// Already applied to the served `start`s.
    pub offset_ms: i32,
}

impl Default for MusicLyricsInfo {
    fn default() -> Self {
        Self {
            enable: true,
            online: false,
            look: "cover".into(),
            offset_ms: 0,
        }
    }
}

/// `state.music.search`: the `[music.search]` settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicSearchInfo {
    /// Recent searches are kept and shown (`music/search.json`).
    pub history: bool,
}

impl Default for MusicSearchInfo {
    fn default() -> Self {
        Self { history: true }
    }
}

/// `state.music.spoken`: the explicit filter now and
/// what passes it, so the app shows a kind (its sidebar group, its Home
/// sections) only while something of it is there; the separate
/// libraries (spaces) with their counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicSpokenInfo {
    /// `hide` or `show`: now (the `music` action `explicit`, else the config).
    pub explicit: String,
    /// The config's starting value.
    pub explicit_config: String,
    /// Shows and books in the merged pages (spaces left out), filter applied.
    pub shows: u32,
    pub books: u32,
    /// Book collections and playlists in the merged pages, filter applied:
    ///the Collections page shows while above 0.
    pub collections: u32,
    pub spaces: Vec<MusicSpaceInfo>,
    /// Bumped when the filter changes: spoken lists are asked again.
    pub rev: u64,
}

/// A separate library (`separate_libraries`): its own space in the app.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicSpaceInfo {
    /// The library id (`music_list` `library`).
    pub id: String,
    pub name: String,
    pub account: String,
    /// `audiobook` or `podcast`.
    pub media: String,
    /// Books or shows in it, filter applied.
    pub count: u32,
}

/// `state.music.autoplay`: autoplay now and its `[music.autoplay]` settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicAutoplayInfo {
    /// On now: the queue toggle (`music` action `autoplay`), else `enable`.
    pub on: bool,
    /// The config's starting value.
    pub enable: bool,
    pub history: u32,
    /// `subsonic`.
    pub source: String,
}

impl Default for MusicAutoplayInfo {
    fn default() -> Self {
        Self {
            on: true,
            enable: true,
            history: 50,
            source: "subsonic".into(),
        }
    }
}

/// `state.music`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MusicInfo {
    pub enable: bool,
    /// `window` (the default), `float`, `drawer`, `dock` or `widget`.
    pub place: String,
    /// With place `window`: `float` (default), `tile` or `rules`.
    #[serde(default = "default_window")]
    pub window: String,
    /// With place `window`: what closing the window does,
    /// `hide` (default) or `quit`.
    #[serde(default = "default_close")]
    pub close: String,
    /// With place `window`: `[music] decorations`, auto (default), app,
    /// system or none (179).
    #[serde(default = "default_decorations")]
    pub decorations: String,
    /// `[music] shuffle_button`: a shuffle button in the
    /// app's playback controls; off by default.
    #[serde(default)]
    pub shuffle_button: bool,
    /// `left`, `right`, `top-left`, `top-right`, `bottom-left`, `bottom-right` or `center`.
    pub position: String,
    pub monitor: String,
    pub monitors: Vec<String>,
    /// Shelves in order: `recent`, `newest`, `starred`, `random`, `frequent`.
    pub home: Vec<String>,
    /// `shelves` or `grid`.
    pub home_look: String,
    /// `off`, `no_account`, `connecting`, `ok`, `offline` or `error`.
    pub status: String,
    /// A kind (never server text or a secret).
    pub error: Option<String>,
    /// With `error` = `player`, why: `not_found` (no mpv), `start` (it
    /// could not be started), `no_ipc` (it never opened its IPC socket),
    /// `crashed`; else `null`.
    #[serde(default)]
    pub player_error: Option<String>,
    pub server: Option<MusicServerInfo>,
    /// `[music.modes] sharing = "hidden"` applies now.
    pub hidden: bool,
    pub player: Option<MusicPlayerInfo>,
    /// The local library store.
    #[serde(default)]
    pub library: MusicLibraryInfo,
    /// The `[music.lyrics]` settings.
    #[serde(default)]
    pub lyrics: MusicLyricsInfo,
    /// The `[music.layout]` settings: the app's starting layout.
    #[serde(default)]
    pub layout: MusicLayoutInfo,
    /// The `[music.search]` settings.
    #[serde(default)]
    pub search: MusicSearchInfo,
    /// Autoplay.
    #[serde(default)]
    pub autoplay: MusicAutoplayInfo,
    /// Every configured account, in config order.
    #[serde(default)]
    pub accounts: Vec<MusicAccountInfo>,
    /// Podcasts and audiobooks: filter, counts, spaces.
    #[serde(default)]
    pub spoken: MusicSpokenInfo,
    /// A sign-in the service runs for the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signin: Option<super::MusicSignIn>,
    /// A connection test the service runs for the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<super::MusicAccountCheck>,
}

fn default_window() -> String {
    "float".into()
}

fn default_close() -> String {
    "hide".into()
}

fn default_decorations() -> String {
    "auto".into()
}

impl Default for MusicInfo {
    fn default() -> Self {
        MusicInfo {
            enable: false,
            place: "window".into(),
            window: default_window(),
            close: default_close(),
            decorations: default_decorations(),
            shuffle_button: false,
            position: "right".into(),
            monitor: "main".into(),
            monitors: Vec::new(),
            home: ["recent", "newest", "starred", "random"]
                .map(String::from)
                .to_vec(),
            home_look: "shelves".into(),
            status: "off".into(),
            error: None,
            player_error: None,
            server: None,
            hidden: false,
            player: None,
            library: MusicLibraryInfo::default(),
            lyrics: MusicLyricsInfo::default(),
            layout: MusicLayoutInfo::default(),
            search: MusicSearchInfo::default(),
            autoplay: MusicAutoplayInfo::default(),
            accounts: Vec::new(),
            spoken: MusicSpokenInfo::default(),
            signin: None,
            check: None,
        }
    }
}
