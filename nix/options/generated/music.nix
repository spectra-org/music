# Generated from Spectra's Rust config types (107). Do not edit by hand:
# run spectra-org/shell/tools/nix-options/gen (the test spectra-org/shell/crates/spectra/tests/nix_options.rs
# fails while this file and the Rust types differ).
{ lib, o }:
let
  t = lib.types;
  d.Account = t.submodule { options = {
    api_key_command = o.opt { type = t.str; description = "A shell command that prints the API key (Audiobookshelf: its API\ntoken); `api_key_file` goes first, then this, then the keyring."; rust = null; };
    api_key_file = o.opt { type = t.str; description = "OpenSubsonic API key (Navidrome 0.55+), used instead of the password."; rust = null; };
    format = o.opt { type = t.str; description = "Stream format (Subsonic `format`, e.g. \"opus\", \"mp3\", \"raw\")."; rust = null; };
    hide_libraries = o.opt { type = (t.listOf t.str); description = "Audiobookshelf libraries (names or ids) left out entirely: never\nsynced or listed; their stored items go at the next sync."; rust = [ ]; };
    kind = o.opt { type = d.Kind; description = "The server type: only Subsonic/OpenSubsonic is built; the\nothers parse so the error can say \"not yet\" instead of \"unknown\"."; rust = "subsonic"; };
    max_bit_rate = o.opt { type = t.ints.u32; description = "Stream transcoding (Subsonic `maxBitRate`, kbit/s; 0 = as stored)."; rust = null; };
    name = o.req { type = t.str; description = "The account's name: unique, used in ids and the keyring key\n(`music/<name>`)."; };
    password_command = o.opt { type = t.str; description = "A shell command (`sh -c`) that prints the server password."; rust = null; };
    password_file = o.opt { type = t.str; description = "A file holding the server password (trimmed); else\n`password_command`, else the keyring."; rust = null; };
    proxy_auth = o.opt { type = d.ProxyAuth; description = "A proxy in front of the server: `basic` sends HTTP Basic with\nevery request (Authelia forward-auth on `/rest`)."; rust = "none"; };
    proxy_password_command = o.opt { type = t.str; description = "A shell command that prints the proxy password."; rust = null; };
    proxy_password_file = o.opt { type = t.str; description = "A file holding the proxy password (with `proxy_auth = \"basic\"`)."; rust = null; };
    proxy_same = o.opt { type = t.bool; description = "The proxy takes the server's password (one secret, not two)."; rust = false; };
    proxy_username = o.opt { type = t.str; description = "The proxy's user (default: `username`)."; rust = null; };
    separate_libraries = o.opt { type = (t.listOf t.str); description = "Audiobookshelf libraries (names or ids) kept apart: their own\nsidebar entry and page, left out of the merged pages and Home."; rust = [ ]; };
    url = o.req { type = t.str; description = "The server's base address (the one the web UI has), https."; };
    username = o.opt { type = t.str; description = "Subsonic user; not needed with an API key."; rust = null; };
  }; };
  d.AppLook = t.submodule { options = {
    font = o.opt { type = t.str; description = "`rubik` | `inter` | `geist`."; rust = null; };
    style = o.opt { type = t.str; description = "`filled` | `outlined` | `flat`."; rust = null; };
  }; };
  d.AppTheme = t.submodule { options = {
    scheme = o.opt { type = t.str; description = "A scheme name: `catppuccin-macchiato` (built in) or a file\n`~/.config/spectra/schemes/<name>.json` (as Spectra's); or an\nabsolute or `~/` path to a base16 YAML (light or dark from its\n`variant`). A bad file logs and the default applies."; rust = null; };
  }; };
  d.Autoplay = t.submodule { options = {
    enable = o.opt { type = t.bool; description = "Autoplay's starting value; the queue toggle overrides it until this\nchanges in the config."; rust = true; };
    history = o.opt { type = (t.ints.between 0 1000); description = "Tracks played this recently are not suggested again (0-1000)."; rust = 50; };
    source = o.opt { type = d.AutoplaySource; description = "Where suggestions come from: the server's Subsonic endpoints\n(`getSimilarSongs2`, `getSimilarSongs`, `getTopSongs`; an AudioMuse\nNavidrome plugin answers these too), or AudioMuse-AI's own API\n(not built yet: rejected)."; rust = "subsonic"; };
  }; };
  d.AutoplaySource = t.enum [ "subsonic" "audiomuse" ];
  d.CloseMode = t.enum [ "hide" "quit" ];
  d.Decorations = t.enum [ "auto" "app" "system" "none" ];
  d.Discs = t.enum [ "headers" "compact" ];
  d.Edit = t.enum [ "inplace" "sheet" ];
  d.Explicit = t.enum [ "hide" "show" ];
  d.Handover = t.enum [ "link" "build" ];
  d.HomeLook = t.enum [ "shelves" "grid" ];
  d.Kind = t.enum [ "subsonic" "audiobookshelf" "jellyfin" "local" ];
  d.Layout = t.submodule { options = {
    discs = o.opt { type = d.Discs; description = "Albums with two or more discs: a header row per disc, or \"1-01\"\nnumbers with a divider."; rust = "headers"; };
    edit = o.opt { type = d.Edit; description = "Edit `inplace` or in a `sheet`."; rust = "inplace"; };
    home = o.opt { type = (t.listOf d.Section); description = "Home's sections; empty: `[music] home` / `home_look`."; };
    library_switch = o.opt { type = d.LibrarySwitch; description = "How a spoken section with two or more libraries picks one: a menu on\nits `header` (default) or a `switch`."; rust = "header"; };
    nav = o.opt { type = d.Nav; description = "`sidebar` with playlists, `rail`, `tabs` or a `bottom` bar."; rust = "sidebar"; };
    now_playing = o.opt { type = d.NowPlaying; description = "A right `panel`, a `bar`, or both."; rust = "panel"; };
    pages = o.opt { type = (t.listOf d.Page); description = "The navigation's pages in order; `None`: the shell's default set."; rust = null; };
    panel_head = o.opt { type = d.PanelHead; description = "The right panel's top: `none` (default) or a `title` (\"Now playing\"\nand a close button; only with `now_playing = \"bar+panel\"`)."; rust = "none"; };
    spoken_panel = o.opt { type = d.SpokenPanel; description = "What now playing lists beside a book or an episode: its `chapters`\nonly (default; nothing for an episode without), or\n`chapters+queue` (Chapters | Up next, an episode Up next | Lyrics)."; rust = "chapters"; };
  }; };
  d.LibrarySwitch = t.enum [ "header" "switch" ];
  d.Lyrics = t.submodule { options = {
    enable = o.opt { type = t.bool; description = "Show lyrics (from the server; with `online` also LRCLIB)."; rust = true; };
    look = o.opt { type = d.LyricsLook; description = "How now playing shows lyrics: the cover turns into them, a full view\nor a strip under the cover."; rust = "cover"; };
    offset_ms = o.opt { type = (t.ints.between (-60000) 60000); description = "Shifts every line: positive shows lines earlier (as LRC's `[offset:]`)."; rust = 0; };
    online = o.opt { type = t.bool; description = "Also ask LRCLIB (sends artist, title, album and length there)."; rust = false; };
  }; };
  d.LyricsLook = t.enum [ "cover" "full" "strip" ];
  d.Modes = t.submodule { options = {
    sharing = o.opt { type = d.Privacy; description = "What a screen share shows of the own player."; rust = "hidden"; };
  }; };
  d.Nav = t.enum [ "sidebar" "rail" "tabs" "bottom" ];
  d.NowPlaying = t.enum [ "panel" "bar" "bar+panel" ];
  d.Page = t.enum [ "home" "albums" "artists" "songs" "playlists" "genres" "search" "queue" "now" "lyrics" ];
  d.PanelHead = t.enum [ "none" "title" ];
  d.Place = t.enum [ "window" "float" "drawer" "dock" "widget" ];
  d.PodcastOrder = t.enum [ "oldest" "newest" ];
  d.Podcasts = t.submodule { options = {
    order = o.opt { type = d.PodcastOrder; description = "A show's episodes oldest first (from the first episode on, the\ndefault: how you listen) or newest first."; rust = "oldest"; };
    play_next = o.opt { type = t.bool; description = "While an episode plays and nothing comes after it, the show's next\none (in its order) is queued."; rust = true; };
  }; };
  d.Position = t.enum [ "left" "right" "top-left" "top-right" "bottom-left" "bottom-right" "center" ];
  d.Privacy = t.enum [ "hidden" "shown" ];
  d.ProxyAuth = t.enum [ "none" "basic" ];
  d.Search = t.submodule { options = {
    history = o.opt { type = t.bool; description = "Keep and show recent searches (in the shell, `music/search.json`)."; rust = true; };
  }; };
  d.Section = t.submodule { options = {
    all = o.opt { type = t.bool; description = "An \"All\" button on the section header (unset: true)."; rust = null; };
    count = o.opt { type = (t.ints.between 1 60); description = "1-60."; rust = null; };
    kind = o.req { type = d.SectionKind; description = "What the section lists (`playlist` and `genre` need `source`)."; };
    look = o.opt { type = d.SectionLook; description = "Shelf, grid, list or playlist hero; unset: the kind's default."; rust = null; };
    rows = o.opt { type = (t.ints.between 1 3); description = "1-3."; rust = null; };
    size = o.opt { type = d.Size; description = "Item size, `s` | `m` | `l` (unset: `m`)."; rust = null; };
    source = o.opt { type = t.str; description = "A playlist id (`playlist`) or a genre name (`genre`)."; rust = null; };
    title = o.opt { type = t.str; description = "At most 80 characters."; rust = null; };
  }; };
  d.SectionKind = t.enum [ "recent" "newest" "frequent" "starred" "random" "playlist" "genre" "top_artists" "recent_songs" "top_songs" "continue_books" "continue_episodes" ];
  d.SectionLook = t.enum [ "shelf" "grid" "list" "playlist-hero" ];
  d.Shelf = t.enum [ "recent" "newest" "starred" "random" "frequent" ];
  d.Size = t.enum [ "s" "m" "l" ];
  d.Spoken = t.submodule { options = {
    progress_refresh_s = o.opt { type = (t.ints.between 0 3600); description = "Seconds between reads of the provider's progress (another device\nlistened) while nothing plays here; 0: only before playing\n(15-3600 otherwise)."; rust = 60; };
    rewind_max_s = o.opt { type = (t.ints.between 0 300); description = "The most smart rewind goes back, seconds (0-300)."; rust = 30; };
    smart_rewind = o.opt { type = t.bool; description = "Resuming after a pause starts a little earlier: about 1 s after\n10 s, 5 s after a minute, 10 s after 10 minutes, 20 s after an\nhour, up to `rewind_max_s`; never into the chapter before. Never\nfor music."; rust = true; };
  }; };
  d.SpokenPanel = t.enum [ "chapters" "chapters+queue" ];
  d.WindowMode = t.enum [ "float" "tile" "rules" ];
in
{
  accounts = o.opt { type = (t.listOf d.Account); description = "Optional: accounts live in the app (its Accounts page or\n`spectra-music login`). One declared here is read-only in the app;\nwith `password_file` / `password_command` it needs no sign-in. Any\nnumber, names unique; the first is the default."; };
  audio_rate = o.opt { type = t.ints.u32; description = "The output sample rate in Hz: 0 (default) follows each file (joins\nwithin an album are bit-exact, PipeWire resamples; a rate change\nbetween tracks reopens the output, about 20 ms of silence); a fixed\nrate (8000-384000) never reopens it, mpv resamples other rates with a\nsmall seam at their joins. Takes effect when the player starts mpv\nagain (`spectra music restart`, or idle)."; rust = 0; };
  autoplay = o.opt { type = d.Autoplay; description = "`[music.autoplay]`."; };
  close = o.opt { type = d.CloseMode; description = "Closing the app window: hide (default) or quit."; rust = "hide"; };
  cover_cache_mb = o.opt { type = (t.ints.between 20 100000); description = "The cover cache's size limit in MB, 20-100000."; rust = 500; };
  decorations = o.opt { type = d.Decorations; description = "With place = \"window\": the desktop's title bar or the window's own\nbuttons."; rust = "auto"; };
  enable = o.opt { type = t.bool; description = "Turns music on (the service, the app, the shell's music parts). Default:\non in music.toml (the app's own file), off as `[music]` in config.toml."; rust = true; };
  explicit = o.opt { type = d.Explicit; description = "Explicit podcasts, episodes and books: `hide` (default) or `show`."; rust = "hide"; };
  home = o.opt { type = (t.listOf d.Shelf); description = "Home's shelves (`[[music.layout.home]]` wins when set)."; rust = [ "recent" "newest" "starred" "random" ]; };
  home_look = o.opt { type = d.HomeLook; description = "How the `home` shelves look: `shelves` or `grid` (see `layout`)."; rust = "shelves"; };
  layout = o.opt { type = d.Layout; description = "`[music.layout]`: the app's starting layout."; };
  look = o.opt { type = d.AppLook; description = "The app's own style and font, only while Spectra writes no\ntheme.json."; };
  lyrics = o.opt { type = d.Lyrics; description = "`[music.lyrics]`."; };
  modes = o.opt { type = d.Modes; description = "`[music.modes]`: what each mode shows."; };
  monitor = o.opt { type = t.str; description = "The monitor for the overlay places and the widget: a role (`main`,\n`secondary`, `left-of-main` ...), a `model:`/`serial:`/`make:`/`desc:`\nspec or a connector. With Spectra, \"Show on\" on the widget is\nremembered and wins."; rust = "main"; };
  place = o.opt { type = d.Place; description = "Where the library opens: an app window (the default), a shell\noverlay, an edge drawer, a dock panel\nor a desktop widget."; rust = "window"; };
  player_handover = o.opt { type = d.Handover; description = "`link` (default) or `build`."; rust = "link"; };
  podcasts = o.opt { type = d.Podcasts; description = "`[music.podcasts]`: order and play next."; };
  position = o.opt { type = d.Position; description = "An edge or a corner (drawer and dock: its edge; widget: its corner)."; rust = "right"; };
  refresh_min = o.opt { type = (t.ints.between 5 1440); description = "Minutes between library syncs, 5-1440."; rust = 60; };
  search = o.opt { type = d.Search; description = "`[music.search]`."; };
  shuffle_button = o.opt { type = t.bool; description = "A shuffle button in the playback controls (off by default; S, the\nqueue header and the page buttons shuffle anyway)."; rust = false; };
  spoken = o.opt { type = d.Spoken; description = "`[music.spoken]`: smart rewind, the provider's progress."; };
  theme = o.opt { type = d.AppTheme; description = "The app's own look, only while Spectra writes no theme.json."; };
  window = o.opt { type = d.WindowMode; description = "With place = \"window\"."; rust = "float"; };
}
