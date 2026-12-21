# Spectra Music

A music app for Linux: albums, playlists, lyrics, podcasts and audiobooks from your own servers. A background service plays through mpv and keeps playing when the window is closed; media keys work through MPRIS. It works on its own or with the [Spectra shell](https://github.com/spectra-org/shell), which adds a drawer, panel or widget for it and the media card.

![The music window](https://spectra-org.github.io/shots/catppuccin-macchiato/MusicWindow-filled--float.webp)

| Server | Sign-in |
| --- | --- |
| Navidrome and other Subsonic/OpenSubsonic servers | user and password, or an API key |
| Audiobookshelf (podcasts, audiobooks) | OpenID Connect in the browser, its user and password, or an API key |
| LRCLIB, for synced lyrics the server lacks (`[lyrics] online`) | none |

Several servers are merged into one library. Secrets go to the keyring, or come from a `password_file` or `password_command`.

## Install

```nix
# flake.nix
inputs.spectra-music.url = "github:spectra-org/music";

# home-manager
imports = [ inputs.spectra-music.homeManagerModules.default ];
programs.spectra.music.enable = true;
```

With the Spectra shell's module you need neither line: it includes this app, so `programs.spectra.music.enable = true` is enough. Then add a server on the app's Accounts page, or:

```sh
spectra-music login https://music.example.com
spectra-music app
```

Settings go under `programs.spectra.music.settings` or in `~/.config/spectra/music.toml`. Every setting: https://spectra-org.github.io/apps/music. Audiobookshelf's sign-in needs a redirect address added on the server; that, the CLI and how the app works inside are in `docs/details.md`.

## Licence

GPL-3.0-only (`LICENSE`). Shared code comes from the [kit](https://github.com/spectra-org/kit).
