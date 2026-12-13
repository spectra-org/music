//! The `[music]` section.

use serde::Deserialize;

macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($v:ident => $s:literal),+ $(,)? } default $d:ident) => {
        $(#[$m])*
        #[derive(Deserialize, serde::Serialize, schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum $name {
            $(
                #[serde(rename = $s)]
                $v,
            )+
        }
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s,)+ }
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::$d
            }
        }
    };
}

mod account;
mod autoplay;
mod file;
pub mod layout;
mod look;
pub mod overlay;
mod podcasts;
mod spoken;
pub use look::{AppLook, AppTheme};
pub use podcasts::{PodcastOrder, Podcasts};
pub use spoken::Spoken;
mod validate;
pub use account::{Account, key, names_library, proxy_key, refresh_key};
pub use autoplay::{Autoplay, AutoplaySource};
pub use file::{Source, load, parse_music_toml, parse_spectra_toml, source};
pub use layout::Layout;
pub use validate::{check_url, valid_name};

str_enum!(
    /// Where the library opens: an app window (the default), a shell
    /// overlay, an edge drawer, a dock panel
    /// or a desktop widget.
    Place { Window => "window", Float => "float", Drawer => "drawer", Dock => "dock", Widget => "widget" } default Window
);
str_enum!(
    /// How the app window is placed: Spectra floats it centred at its
    /// preferred size, Hyprland tiles it like any window, or only the
    /// user's window rules decide.
    WindowMode { Float => "float", Tile => "tile", Rules => "rules" } default Float
);
str_enum!(
    /// What closing the app window does: hide it (the app
    /// keeps running with its pages, so it opens again at once) or end the
    /// app process.
    CloseMode { Hide => "hide", Quit => "quit" } default Hide
);
str_enum!(
    /// The app window's title bar and buttons (179 WC1): `auto` draws the
    /// window's own minimize, maximize and close in its header on a
    /// floating desktop (KDE, GNOME) and nothing on a tiling one (Hyprland,
    /// sway, niri, river); `app` always the window's own buttons (no
    /// desktop title bar); `system` the desktop's title bar; `none`
    /// neither (the header still moves the window, the edges resize).
    Decorations { Auto => "auto", App => "app", System => "system", None => "none" } default Auto
);
str_enum!(
    /// An edge or a corner (drawer and dock: its edge; widget: its corner).
    Position {
        Left => "left", Right => "right", TopLeft => "top-left", TopRight => "top-right",
        BottomLeft => "bottom-left", BottomRight => "bottom-right", Center => "center"
    } default Right
);
str_enum!(HomeLook { Shelves => "shelves", Grid => "grid" } default Shelves);
str_enum!(
    Shelf { Recent => "recent", Newest => "newest", Starred => "starred", Random => "random", Frequent => "frequent" } default Recent
);
str_enum!(
    /// A proxy in front of the server: `basic` sends HTTP Basic with
    /// every request (Authelia forward-auth on `/rest`).
    ProxyAuth { None => "none", Basic => "basic" } default None
);
str_enum!(
    /// What a screen share shows of the own player.
    Privacy { Hidden => "hidden", Shown => "shown" } default Hidden
);
str_enum!(
    /// How now playing shows lyrics: the cover turns into them, a full view
    /// or a strip under the cover.
    LyricsLook { Cover => "cover", Full => "full", Strip => "strip" } default Cover
);
str_enum!(
    /// When a running player is replaced by this daemon's: only
    /// for another link version (default), or also for another build.
    Handover { Link => "link", Build => "build" } default Link
);
str_enum!(
    /// The server type: only Subsonic/OpenSubsonic is built; the
    /// others parse so the error can say "not yet" instead of "unknown".
    Kind { Subsonic => "subsonic", Audiobookshelf => "audiobookshelf", Jellyfin => "jellyfin", Local => "local" } default Subsonic
);

str_enum!(
    /// Items the server marks explicit: left out of
    /// every list (default) or shown. The starting value: the app switches
    /// it while running (`music` action `explicit`).
    Explicit { Hide => "hide", Show => "show" } default Hide
);

#[derive(Deserialize, Debug, Clone, Default, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Modes {
    pub sharing: Privacy,
}

/// `[music.lyrics]`.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Lyrics {
    /// Show lyrics (from the server; with `online` also LRCLIB).
    pub enable: bool,
    /// Also ask LRCLIB (sends artist, title, album and length there).
    pub online: bool,
    /// Shifts every line: positive shows lines earlier (as LRC's `[offset:]`).
    #[schemars(range(min = -60000, max = 60000))]
    pub offset_ms: i32,
    pub look: LyricsLook,
}

impl Default for Lyrics {
    fn default() -> Self {
        Self {
            enable: true,
            online: false,
            offset_ms: 0,
            look: LyricsLook::Cover,
        }
    }
}

/// `[music.search]`.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Search {
    /// Keep and show recent searches (in the shell, `music/search.json`).
    pub history: bool,
}

impl Default for Search {
    fn default() -> Self {
        Self { history: true }
    }
}

#[derive(Deserialize, Debug, Clone, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Turns music on (the service, the app, the shell's music parts). Default:
    /// on in music.toml (the app's own file), off as `[music]` in config.toml.
    pub enable: bool,
    pub place: Place,
    /// With place = "window".
    pub window: WindowMode,
    /// Closing the app window: hide (default) or quit.
    pub close: CloseMode,
    /// With place = "window": the desktop's title bar or the window's own
    /// buttons.
    pub decorations: Decorations,
    /// A shuffle button in the playback controls (off by default; S, the
    /// queue header and the page buttons shuffle anyway).
    pub shuffle_button: bool,
    pub position: Position,
    /// The monitor for the overlay places and the widget: a role (`main`,
    /// `secondary`, `left-of-main` ...), a `model:`/`serial:`/`make:`/`desc:`
    /// spec or a connector. With Spectra, "Show on" on the widget is
    /// remembered and wins.
    pub monitor: String,
    /// Home's shelves (`[[music.layout.home]]` wins when set).
    pub home: Vec<Shelf>,
    /// How the `home` shelves look: `shelves` or `grid` (see `layout`).
    pub home_look: HomeLook,
    /// Optional: accounts live in the app (its Accounts page or
    /// `spectra-music login`). One declared here is read-only in the app;
    /// with `password_file` / `password_command` it needs no sign-in. Any
    /// number, names unique; the first is the default.
    pub accounts: Vec<Account>,
    /// `[music.modes]`: what each mode shows.
    pub modes: Modes,
    /// Minutes between library syncs, 5-1440.
    #[schemars(range(min = 5, max = 1440))]
    pub refresh_min: u32,
    /// The cover cache's size limit in MB, 20-100000.
    #[schemars(range(min = 20, max = 100000))]
    pub cover_cache_mb: u32,
    pub lyrics: Lyrics,
    /// `[music.layout]`: the app's starting layout.
    pub layout: Layout,
    /// `link` (default) or `build`.
    pub player_handover: Handover,
    /// `[music.search]`.
    pub search: Search,
    /// The app's own look, only while Spectra writes no theme.json.
    pub theme: AppTheme,
    /// The app's own style and font, only while Spectra writes no
    /// theme.json.
    pub look: AppLook,
    /// The output sample rate in Hz: 0 (default) follows each file (joins
    /// within an album are bit-exact, PipeWire resamples; a rate change
    /// between tracks reopens the output, about 20 ms of silence); a fixed
    /// rate (8000-384000) never reopens it, mpv resamples other rates with a
    /// small seam at their joins. Takes effect when the player starts mpv
    /// again (`spectra music restart`, or idle).
    pub audio_rate: u32,
    /// `[music.autoplay]`.
    pub autoplay: Autoplay,
    /// Explicit podcasts, episodes and books: `hide` (default) or `show`.
    pub explicit: Explicit,
    /// `[music.podcasts]`: order and play next.
    pub podcasts: Podcasts,
    /// `[music.spoken]`: smart rewind, the provider's progress.
    pub spoken: Spoken,
    /// Every account with what the app changed (`overlay::applied`);
    /// empty: the config as read (`overlay::entries` falls back).
    #[serde(skip)]
    pub catalog: Vec<overlay::Entry>,
    /// The config's own accounts, before the overlay.
    #[serde(skip)]
    pub base: Vec<Account>,
    /// The file sets `enable` (music.toml always does): without it, music
    /// counts as on where it is installed (a fresh install opens the app's
    /// Add account, never "off").
    #[serde(skip)]
    pub enable_set: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enable: false,
            place: Place::Window,
            window: WindowMode::Float,
            close: CloseMode::Hide,
            decorations: Decorations::Auto,
            shuffle_button: false,
            position: Position::Right,
            monitor: "main".into(),
            home: vec![Shelf::Recent, Shelf::Newest, Shelf::Starred, Shelf::Random],
            home_look: HomeLook::Shelves,
            accounts: Vec::new(),
            modes: Modes::default(),
            refresh_min: 60,
            cover_cache_mb: 500,
            lyrics: Lyrics::default(),
            layout: Layout::default(),
            player_handover: Handover::Link,
            search: Search::default(),
            theme: AppTheme::default(),
            look: AppLook::default(),
            audio_rate: 0,
            autoplay: Autoplay::default(),
            explicit: Explicit::Hide,
            podcasts: Podcasts::default(),
            spoken: Spoken::default(),
            catalog: Vec::new(),
            base: Vec::new(),
            enable_set: false,
        }
    }
}

#[cfg(test)]
mod tests;
