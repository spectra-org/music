# Spectra Music: details

For contributors and for setups beyond the README: how it works now, the CLI, per-part setup and where the code is.

A music app for Navidrome / Subsonic / OpenSubsonic servers, part of Spectra
(decisions 072–083) but usable on its own: no shell and no daemon needed.

- `crates/music-core` (`spectra-music-core`): the model (wire types), the
  config (`music.toml`), the service protocol, paths and how to start the
  service. No runtime; what every client builds on.
- `crates/music-service` (`spectra-music`, binary `spectra-music`): the
  service (library store and sync, covers, lyrics, the player engine with
  mpv, MPRIS, scrobbles; `src/service/`), its CLI (`src/cli/`) and the app
  launcher.
- `shell/`: the app's QML. `music-app.qml` is the entry (`qs -p`),
  `modules/music` the data (`MusicLink` is the connection to the service),
  `designs/minimal/music` the looks.
- `nix/`: the package (`nix build .#spectra-music`), the launcher entry
  "Spectra Music" and its icon.

## What it supports

| Server | Sign-in |
| --- | --- |
| Navidrome and other Subsonic/OpenSubsonic servers | user and password, or an API key |
| Audiobookshelf (podcasts, audiobooks) | OpenID Connect in the browser, its user and password, or an API key |
| LRCLIB, for synced lyrics the server lacks (`[lyrics] online`) | none |

Several servers are merged into one library. Secrets go to the keyring, or come from a `password_file` or `password_command`.


## How it works now

- One service per session, `spectra-music serve`, owns everything: library store and sync, covers, lyrics, the queue, the player (mpv), MPRIS ("Spectra"), scrobbles, accounts. Socket `$XDG_RUNTIME_DIR/spectra-music.sock` (or `<SPECTRA_SOCKET>-music`), log `music/service.log` in the state dir. It outlives the daemon and the shell, and ends 10 s after it has nothing to play and no client.
- Clients of the service: the app window (`music-app.qml`, its own Quickshell process started through `spectra-qsapp`; class `spectra-music`, IPC target `musicapp`), Spectra's shell (`MusicLink` in `modules/music`), the CLI, and the Spectra daemon ([`shell: crates/music-client`](https://github.com/spectra-org/shell/blob/master/crates/music-client): keeps the service running, sends the share privacy `host`, mirrors `state.music` stripped by `MusicInfo::for_host`).
- Who starts it: the daemon while music is on, the app, the CLI controls, the shell on use. Binary: `SPECTRA_MUSIC`, else beside the caller, else PATH; through the `spectra-music` user unit when `SPECTRA_SERVICES=systemd`.
- Providers sit behind the port `Provider` (music-core `provider/`): Subsonic/OpenSubsonic and Audiobookshelf adapters, wrapped by `source/scoped` (ids `<account>:<id>` everywhere) and `source/fleet` (accounts merged, calls routed by id).
- Accounts live in the app (`music/accounts.json`, the accounts kit); secrets in the keyring (`music/<name>`) or a `password_file`/`password_command`.
- Config: `SPECTRA_MUSIC_CONFIG`, else `music.toml`, else `[music]` in config.toml; the service watches it (a valid change restarts the library side, playback goes on). Main keys: `place = "window"` (default), `[music.layout]`, `[music.autoplay]`, `[music.lyrics]`, `[music.podcasts]`, `[music.spoken]`, `[music.modes] sharing`, `decorations` (179 WC1: on KDE, GNOME the window has no desktop title bar and its own minimize, maximize, close at the header's end; the header's empty space moves it, the edges resize; `auto` | `app` | `system` | `none`; on Hyprland nothing changes).
- What it keeps in `music/` in the state dir: `library.db` (SQLite store, lyrics cache), `covers/`, `player.json` (settings, queue, position), `layout.json`, `search.json`, `window.json`, `filters.json`, `podcasts.json`.
- Updates: `spectra-music restart` or `handover` (the unit's reload) starts a new service that takes over and plays on; the daemon does the same for a service of another install (108). A switch asks several times within a second: take-overs go one at a time, one asked while another still loads hands the playing on.
- History: decisions 072, 073, 074, 076-078, 080-086, 089, 100, 106, 108 ([shell: docs/decisions](https://github.com/spectra-org/shell/blob/master/docs/decisions)). 075 (the player in its own process) was replaced by 083 (one service owns the player); 082 (the app window's own process) still holds.

## Use

```
spectra-music login https://music.example.com   # adds the account to the app (106)
spectra-music app                                # the window; starts the service
spectra-music status | sync [--full] | play | pause | toggle | next | prev | restart | quit
```

Audiobookshelf (086): `spectra-music login <url> --kind audiobookshelf`
opens ABS's OpenID Connect login (e.g. Authelia) in the browser (`$BROWSER`,
else `xdg-open`) and stores the access and refresh token in the keyring
(`music/<name>`, `music/<name>/refresh`; the service renews the access
token itself). ABS must allow the address it sends the browser back to
(Settings > Authentication > OpenID Connect > Allowed Mobile Redirect URIs).
With the package's link handler the login asks for `spectramusic://oauth`;
a server that refuses it (a default ABS allows only its phone app's
`audiobookshelf://oauth`) is asked again at once with that one, so a
default ABS needs no change. The handler takes both schemes; it hands an
`audiobookshelf://` link on only with a `state`, and the waiting login uses
only its own state (another app's link, or one while no login waits, is
ignored). Without the handler (a dev build) add
`http://localhost/spectra-music`: the browser can't reach it, paste that
address into the terminal. ABS refuses
addresses with a port, so no loopback listener. `--redirect app|paste|<uri>`
picks one (default: app when the handler is installed). `--token`: paste an
API token instead (Settings > API Keys).

The add form (Accounts page) tests the server first and offers only the
sign-ins its `/status` lists (`authMethods`): the browser with `openid`,
ABS's own user and password with `local` (`POST /login` with
`x-return-tokens: true`; the tokens go to the keyring, never the password),
an API key always. The proxy fields ("A login page in front") show only
once the test met a login Spectra can answer: a 401 with
`WWW-Authenticate: Basic`, or a redirect to a login on another host; a
redirect on the server's own host is the wrong address, a refusal without
Basic `blocked`. A return address refused (ours and ABS's default) is named in the error.

Accounts (100, 106): accounts live in the app, in `music/accounts.json` in
the state dir (the accounts kit, [`kit: crates/accounts`](https://github.com/spectra-org/kit/blob/master/crates/accounts)); add them on the
Accounts page (sidebar foot) or with `spectra-music login`, secrets in the
keyring. `[[accounts]]` in music.toml stay optional: such an account is
managed there (its fields locked in the app); without `password_file` /
`password_command` a fresh install shows "Sign in needed" with a Sign in
button. Accounts music.toml had before 106 were copied into the app once
(logged); you may remove them from music.toml. Removing a declared-only
account from music.toml removes it from the app (its keyring entry stays
until Sign out).

Libraries (086): `spectra-music libraries [account]` lists each server
library (media, id, name). In an Audiobookshelf account,
`hide_libraries = ["Hypno"]` leaves libraries out entirely and
`separate_libraries = ["Hypno"]` keeps them apart: never mixed into the
merged pages or Home; the Audiobooks (or Podcasts) section header picks
between the merged side and each separate library ("HÖRBÜCHER ⌄" in
the header style opens a menu; `[music.layout] library_switch = "switch"`: the older
switch in the header). Names (any case) or ids.
`[music] explicit = "hide"` (default) | `"show"` starts the explicit filter;
the "Show explicit books and podcasts" switch on an Audiobookshelf
account's Accounts page flips it while the app runs (kept in
`music/filters.json`).

Authors, series and collections (086): synced from Audiobookshelf with
the books (author descriptions and images, series in order with their
places and "N of M finished", collections and your book playlists under
Audiobooks > Collections); counts follow the explicit filter, and one
with nothing left to show leaves the lists.

Config: `SPECTRA_MUSIC_CONFIG`, else `~/.config/spectra/music.toml` (the keys
of Spectra's `[music]` table at the top level; `enable` defaults to true),
else the `[music]` table of Spectra's `config.toml`. Home Manager:
`programs.spectra.music.enable` (and `.settings` for music.toml).

The service listens on `$XDG_RUNTIME_DIR/spectra-music.sock` (protocol in
Spectra's `docs/protocol.md`, "Music service") and keeps its state in
`~/.local/state/spectra/music/`.

## The shared kit

this repo depends on nothing feature-specific in Spectra, only on a small
kit, so it can move to its own repository later (with the kit as a flake
input or copied along):

- Rust: `spectra-rt` (the async runtime facade), `spectra-macros` (its test
  attribute), `spectra-secret` (keyring, password files and commands),
  `spectra-accounts` (the accounts kit), `spectra-servicekit` (paths,
  launch, config, socket claim), `spectra-qsapp` (the app window process).
- QML: the links in `shell/` point into the QML kit [`kit: qml`](https://github.com/spectra-org/kit/blob/master/qml): `core` (Theme,
  ThemeFile, SessionEnv), `modules/windows`, and from the minimal design `Look`,
  `blocks`, `motion`, `AppWindow`, `SelectionRing`, `CalendarMenu`;
  the accounts kit (`modules/accounts`, `designs/minimal/accounts`);
  `assets/fonts`. Quickshell loads only files under the entry's directory,
  and follows links inside it, so the app's root is this `shell/` with the
  kit linked in. Spectra's shell, the other way, links `modules/music` and
  `designs/minimal/music` from here. The packages copy with links resolved.

The repo boundaries keep both directions (145): the shell uses only
`spectra-music-core` (a Cargo dependency on this repo) and the links its `links.txt` lists.

## Look

The app looks like Spectra and follows it live: Spectra writes its resolved
theme to `~/.local/state/spectra/theme.json` and the kit's `ThemeFile` reads
it. Without Spectra, music.toml can set `[theme] scheme = "<name>"` (built-in
`catppuccin-macchiato`, or `~/.config/spectra/schemes/<name>.json`, or the
absolute or `~/` path of a base16 YAML, light or dark from its `variant`) and
`[look] style = "filled" | "outlined" | "flat"`, `font = "rubik" | "inter" |
"geist"`; Spectra's theme wins whenever it is there.

## Files

- `crates/music-core/`: `model/` (wire types; `host.rs`: `MusicInfo::for_host`), `config/`, `protocol.rs`, `provider/` (the `Provider` port), `paths.rs`, `launch.rs`.
- `crates/music-service/`: `service/`, `hub.rs`, `run/`, `library/` (store, sync), `subsonic/`, `audiobookshelf/`, `source/` (scoped, fleet), `engine/` (player, kinds, autoplay), `player/`, `queue/`, `similar/`, `lyrics/`, `covers.rs`, `mpris/`, `login/`, `run/accounts` (the accounts actions), `check/`, `migrate/`, `link/`, `cli/`.
- `shell/music-app.qml`: the app entry; `shell/modules/music/` (data, `MusicLink`, `keys.js`), `shell/designs/minimal/music/` (the looks; linked into Spectra's shell).
- `nix/`: `package.nix`, the icon.
- Spectra side: [`shell: crates/music-client`](https://github.com/spectra-org/shell/blob/master/crates/music-client) (the daemon's client).
- Probes: [`shell: tools/music-accounts-test`](https://github.com/spectra-org/shell/blob/master/tools/music-accounts-test) (`run.sh`, `live.sh`, `onboard.sh`), `tools/music-keys-test/`, [`shell: tools/music-scroll-test`](https://github.com/spectra-org/shell/blob/master/tools/music-scroll-test), `tools/build-test/` (108 hand-over); gallery pages `Music*` (e.g. MusicApp, MusicWindow, MusicAccounts, MusicSpokenPlay, MusicAutoplay).
