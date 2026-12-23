# Spectra Music

A music app for Linux that plays from your own servers.

![The music window](https://spectra-org.github.io/shots/catppuccin-macchiato/MusicWindow-filled--float.webp)

## Features

- Navidrome and other Subsonic/OpenSubsonic servers, and Audiobookshelf for podcasts and audiobooks.
- Several servers merged into one library.
- Synced lyrics, from the server or LRCLIB.
- Plays through mpv in a background service, so music keeps going when the window is closed.
- Media keys through MPRIS.
- Works on its own. With the [Spectra shell](https://github.com/spectra-org/shell) you also get a drawer, panel or widget and the media card.

## Install

```nix
# flake.nix
inputs.spectra-music.url = "github:spectra-org/music";

# home-manager
imports = [ inputs.spectra-music.homeManagerModules.default ];
programs.spectra.music.enable = true;
```

With the Spectra shell's module, `programs.spectra.music.enable = true` is enough.

## Usage

```sh
spectra-music login https://music.example.com   # or the app's Accounts page
spectra-music app
spectra-music toggle | next | prev
```

Passwords go to the keyring, or come from a `password_file` or `password_command`.

## Configuration

Settings go in `programs.spectra.music.settings` or `~/.config/spectra/music.toml`. Every setting: [spectra-org.github.io/apps/music](https://spectra-org.github.io/apps/music). Audiobookshelf sign-in, the full CLI and how it works: [`docs/details.md`](docs/details.md).

## Development

```sh
nix develop -c cargo test --workspace
nix flake check
```

## License

GPL-3.0-only. Shared code comes from the [kit](https://github.com/spectra-org/kit).
