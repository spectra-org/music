//! What the worker publishes: `state.music` (`MusicInfo`, with the
//! library's part) and the hidden flag for the player.

use super::*;

impl Worker {
    pub(super) fn info(&self) -> MusicInfo {
        let c = &self.cfg;
        let player_error = self.player_error.as_deref();
        MusicInfo {
            enable: c.enable,
            place: c.place.as_str().into(),
            window: c.window.as_str().into(),
            close: c.close.as_str().into(),
            decorations: c.decorations.as_str().into(),
            shuffle_button: c.shuffle_button,
            position: c.position.as_str().into(),
            monitor: c.monitor.clone(),
            // The host (Spectra) knows the monitors and fills them in.
            monitors: Vec::new(),
            home: c.home.iter().map(|s| s.as_str().to_string()).collect(),
            home_look: c.home_look.as_str().into(),
            status: if !c.enable {
                "off"
            } else if self.accounts.is_empty() {
                "no_account"
            } else if player_error.is_some() && self.error.is_none() {
                "error"
            } else {
                self.status
            }
            .into(),
            error: if !c.enable || self.accounts.is_empty() {
                None
            } else if let Some(e) = self.error {
                Some(e.into())
            } else {
                player_error.map(|_| "player".into())
            },
            player_error: if !c.enable || self.accounts.is_empty() || self.error.is_some() {
                None
            } else {
                player_error.map(Into::into)
            },
            server: self.server.clone(),
            hidden: self.hidden(),
            player: if c.enable && !self.accounts.is_empty() {
                // Hidden at once, before the player hears of it.
                self.player.clone().map(|mut p| {
                    if self.hidden() {
                        p.track = MusicTrack {
                            id: p.track.id,
                            duration: p.track.duration,
                            starred: p.track.starred,
                            ..Default::default()
                        };
                    }
                    p
                })
            } else {
                None
            },
            library: if c.enable && !self.accounts.is_empty() {
                self.library_info()
            } else {
                MusicLibraryInfo::default()
            },
            lyrics: crate::lyrics::info(&c.lyrics),
            layout: c.layout.info(),
            search: spectra_music_core::model::MusicSearchInfo {
                history: c.search.history,
            },
            autoplay: spectra_music_core::model::MusicAutoplayInfo {
                on: self.autoplay_on.unwrap_or(c.autoplay.enable),
                enable: c.autoplay.enable,
                history: c.autoplay.history,
                source: c.autoplay.source.as_str().into(),
            },
            accounts: if c.enable {
                self.accounts_info()
            } else {
                Vec::new()
            },
            spoken: self.spoken_info(),
            signin: self.signin_info(),
            check: self.check.clone(),
        }
    }

    pub(super) fn publish(&mut self, bus: &Bus) {
        let info = self.info();
        if self.last_info.as_ref() != Some(&info) {
            bus.publish(Event::MusicInfoChanged(Arc::new(info.clone())));
            self.last_info = Some(info);
        }
        let hidden = self.hidden();
        if let Link::Up(t) = &self.link
            && self.hidden_sent != Some(hidden)
        {
            let _ = t.send(ToPlayer::Hidden { on: hidden });
            self.hidden_sent = Some(hidden);
        }
    }

    pub(super) fn library_info(&self) -> MusicLibraryInfo {
        let s = &self.lib_stats;
        MusicLibraryInfo {
            status: self.lib_status.into(),
            synced_at: s.synced_at,
            albums: s.albums,
            artists: s.artists,
            tracks: s.tracks,
        }
    }
}
