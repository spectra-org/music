//! What a host may keep of `state.music` (AGENTS privacy rule): the
//! Spectra daemon mirrors the service's state for widget placement and the
//! share privacy, but track titles, artists, albums, ids and covers never
//! go to it (nor book or episode titles, nor library names). The shell and
//! the app get those from the service itself (MusicLink) or from MPRIS.

use super::{MusicInfo, MusicTrack};

impl MusicInfo {
    /// The host's copy: the player keeps its playback facts (playing,
    /// position, duration, volume, queue counters) and the track only its
    /// duration and media kind; library names are dropped.
    pub fn for_host(mut self) -> Self {
        if let Some(p) = &mut self.player {
            p.track = MusicTrack {
                media: p.track.media,
                duration: p.track.duration,
                ..Default::default()
            };
        }
        for a in &mut self.accounts {
            a.libraries.clear();
            // The server, its lines and what it holds stay with the app.
            a.url.clear();
            a.host.clear();
            a.config.clear();
            a.counts = Default::default();
        }
        self.spoken.spaces.clear();
        self.signin = None;
        self.check = None;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        MediaKind, MusicAccountInfo, MusicLibraryRef, MusicPlayerInfo, MusicSpaceInfo,
    };
    use super::*;

    fn track(media: MediaKind) -> MusicTrack {
        MusicTrack {
            id: "home:t1".into(),
            account: "home".into(),
            media,
            title: "Never Found the Time".into(),
            artist: "America".into(),
            artist_id: Some("home:ar1".into()),
            album: "Hat Trick".into(),
            album_id: Some("home:al1".into()),
            track: Some(3),
            disc: Some(1),
            year: Some(1973),
            duration: 214,
            cover: Some("/home/u/.local/state/spectra/music/covers/home@al1-600.jpg".into()),
            starred: true,
            auto: false,
        }
    }

    fn info(media: MediaKind) -> MusicInfo {
        MusicInfo {
            player: Some(MusicPlayerInfo {
                playing: true,
                position: 12.5,
                duration: 214.0,
                count: 9,
                index: 2,
                track: track(media),
                ..Default::default()
            }),
            accounts: vec![MusicAccountInfo {
                name: "books".into(),
                url: "https://abs.example.net".into(),
                host: "abs.example.net".into(),
                config: "[[accounts]]".into(),
                libraries: vec![MusicLibraryRef {
                    name: "Private".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            spoken: super::super::MusicSpokenInfo {
                spaces: vec![MusicSpaceInfo {
                    name: "Private".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn no_track_text_ids_or_cover_reach_the_host() {
        for media in [MediaKind::Music, MediaKind::Podcast, MediaKind::Audiobook] {
            let h = info(media).for_host();
            let p = h.player.as_ref().unwrap();
            assert!(p.playing);
            assert_eq!(
                (p.position, p.duration, p.index, p.count),
                (12.5, 214.0, 2, 9)
            );
            assert_eq!(
                p.track,
                MusicTrack {
                    media,
                    duration: 214,
                    ..Default::default()
                }
            );
            assert!(h.accounts[0].libraries.is_empty());
            assert!(h.spoken.spaces.is_empty());
            let json = serde_json::to_string(&h).unwrap();
            for secret in [
                "Never Found",
                "America",
                "Hat Trick",
                "home:t1",
                "home:al1",
                "home:ar1",
                "covers",
                "Private",
                "1973",
                "example.net",
                "[[accounts]]",
            ] {
                assert!(!json.contains(secret), "{secret} in {json}");
            }
        }
    }

    #[test]
    fn nothing_playing_stays_nothing() {
        assert_eq!(MusicInfo::default().for_host(), MusicInfo::default());
    }
}
