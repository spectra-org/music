//! The CLI's words: `status` and the library line.

use spectra_music_core::model::{MusicInfo, MusicLibraryInfo};

mod libraries;
pub use libraries::{format_libraries, libraries_lines};

pub fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// `state.music.player_error` in words.
fn player_words(why: &str) -> &str {
    match why {
        "not_found" => "mpv not found",
        "start" => "mpv could not be started",
        "no_ipc" => "mpv did not open its IPC socket",
        "crashed" => "mpv stopped; restarting it",
        other => other,
    }
}

pub fn format_status(m: &MusicInfo, now_ms: u64) -> String {
    if !m.enable {
        return "music is off: set [music] enable = true\n".into();
    }
    if m.status == "no_account" {
        return "no account: run `spectra-music login <url>` and add the lines it prints\n".into();
    }
    let mut out = m.status.clone();
    if let Some(e) = &m.error {
        match m.player_error.as_deref() {
            Some(why) if e == "player" => {
                out.push_str(&format!(": player ({})", player_words(why)))
            }
            _ => out.push_str(&format!(": {e}")),
        }
    }
    if let Some(s) = &m.server {
        out.push_str(&format!(", {}", s.name));
        if let Some(v) = &s.version {
            out.push_str(&format!(" (server {v})"));
        }
    }
    out.push('\n');
    out.push_str(&library_line(&m.library, now_ms));
    out.push_str(&libraries_lines(m));
    match &m.player {
        None => out.push_str("nothing queued\n"),
        Some(p) => {
            let pos = if p.playing {
                p.position + now_ms.saturating_sub(p.position_at) as f64 / 1000.0
            } else {
                p.position
            };
            let what = if m.hidden || p.track.title.is_empty() {
                "(hidden while sharing)".to_string()
            } else {
                format!("{} - {}", p.track.artist, p.track.title)
            };
            out.push_str(&format!(
                "{} {what}  {}/{}  track {} of {}, volume {}, shuffle {}, repeat {}\n",
                if p.playing {
                    "playing"
                } else if m.player_error.is_some() {
                    "stopped (no player)"
                } else {
                    "paused"
                },
                mmss(pos.min(p.duration.max(pos))),
                mmss(p.duration),
                p.index + 1,
                p.count,
                p.volume,
                if p.shuffle { "on" } else { "off" },
                p.repeat
            ));
        }
    }
    out
}

/// `state.music.library` in words.
pub fn library_line(l: &MusicLibraryInfo, now_ms: u64) -> String {
    let counts = format!(
        "{} albums, {} artists, {} tracks",
        l.albums, l.artists, l.tracks
    );
    let ago = l.synced_at.map(|t| {
        let min = now_ms.saturating_sub(t) / 60_000;
        match min {
            0 => "synced just now".to_string(),
            m if m < 120 => format!("synced {m} min ago"),
            m => format!("synced {} h ago", m / 60),
        }
    });
    match l.status.as_str() {
        "never" => "library: not synced yet\n".into(),
        "syncing" => format!("library: syncing ({counts} so far)\n"),
        "ok" => format!("library: {counts}, {}\n", ago.unwrap_or_default()),
        other => format!(
            "library: {counts}; last sync {other}{}\n",
            ago.map(|a| format!(", {a}")).unwrap_or_default()
        ),
    }
}

#[cfg(test)]
mod tests {
    use spectra_music_core::model::{MusicPlayerInfo, MusicServerInfo, MusicTrack};

    use super::*;

    #[test]
    fn status_lines() {
        assert!(format_status(&MusicInfo::default(), 0).starts_with("music is off"));
        let mut m = MusicInfo {
            enable: true,
            status: "ok".into(),
            server: Some(MusicServerInfo {
                name: "home".into(),
                version: Some("0.55.2".into()),
                open_subsonic: true,
            }),
            ..Default::default()
        };
        assert_eq!(
            format_status(&m, 0),
            "ok, home (server 0.55.2)\nlibrary: not synced yet\nnothing queued\n"
        );
        m.player = Some(MusicPlayerInfo {
            playing: true,
            position: 10.0,
            position_at: 1000,
            duration: 200.0,
            volume: 80,
            repeat: "all".into(),
            index: 1,
            count: 9,
            track: MusicTrack {
                title: "Song".into(),
                artist: "Band".into(),
                ..Default::default()
            },
            ..Default::default()
        });
        assert_eq!(
            format_status(&m, 6000).lines().nth(2).unwrap(),
            "playing Band - Song  0:15/3:20  track 2 of 9, volume 80, shuffle off, repeat all"
        );
        m.hidden = true;
        assert!(format_status(&m, 6000).contains("(hidden while sharing)"));
        m.hidden = false;
        m.status = "error".into();
        m.error = Some("player".into());
        m.player_error = Some("not_found".into());
        m.player.as_mut().unwrap().playing = false;
        let s = format_status(&m, 6000);
        assert!(s.starts_with("error: player (mpv not found), home"), "{s}");
        assert!(s.contains("stopped (no player) Band - Song"), "{s}");
        m.player_error = None;
        m.error = Some("auth".into());
        assert!(format_status(&m, 0).starts_with("error: auth, home"));
    }
}

#[cfg(test)]
mod library_tests {
    use super::*;

    #[test]
    fn library_lines() {
        let mut l = MusicLibraryInfo {
            status: "ok".into(),
            synced_at: Some(0),
            albums: 12,
            artists: 3,
            tracks: 140,
        };
        assert_eq!(
            library_line(&l, 5 * 60_000),
            "library: 12 albums, 3 artists, 140 tracks, synced 5 min ago\n"
        );
        l.status = "offline".into();
        assert_eq!(
            library_line(&l, 3 * 3_600_000),
            "library: 12 albums, 3 artists, 140 tracks; last sync offline, synced 3 h ago\n"
        );
        l.status = "syncing".into();
        assert!(library_line(&l, 0).starts_with("library: syncing (12 albums"));
    }
}
