//! Playback: starting mpv, loading the current entry (and the next one
//! gapless), and what mpv reports back.

use super::*;

impl Engine {
    pub(super) fn ensure_player(&mut self) -> UnboundedSender<PlayerCmd> {
        if let Some(p) = &self.player {
            return p.clone();
        }
        let headers = self.headers_of(self.queue.index());
        let audio_rate = self.accounts.first().map_or(0, |a| a.audio_rate);
        self.player_setup = (headers.clone(), audio_rate);
        let p = self.deps.player.start(
            Setup {
                headers,
                volume: self.volume,
                audio_rate,
            },
            self.events_tx.clone(),
        );
        self.player = Some(p.clone());
        p
    }

    pub(super) fn send(&mut self, c: PlayerCmd) {
        let p = self.ensure_player();
        let _ = p.send(c);
    }

    pub(super) fn media(&self, i: usize, start: f64) -> Option<Media> {
        let src = self.source.as_ref()?;
        let e = self.queue.get(i)?;
        Some(Media {
            token: e.uid,
            url: self
                .opened_url(e.uid)
                .unwrap_or_else(|| src.stream_url(&e.track.item.id)),
            start,
        })
    }

    /// What follows gapless: not across accounts whose stream headers
    /// differ (mpv has one set; it starts again for the other), and
    /// only where the kind plays gapless.
    pub(super) fn next_media(&self) -> Option<Media> {
        let i = self.queue.next_index(true)?;
        if !self.rules().gapless || self.headers_of(i) != self.headers_of(self.queue.index()) {
            return None;
        }
        self.media(i, 0.0)
    }

    /// Plays (or loads paused) the current entry from `start`.
    pub(super) fn load_current(&mut self, play: bool, start: f64) -> Result<(), &'static str> {
        if !self.queue.is_empty() && self.needs_open(play, start) {
            // A book or an episode: its session first (spoken.rs).
            self.restore_at = None;
            self.queue.accept_current();
            self.loaded = false;
            self.playing = play;
            self.position = start;
            self.duration = 0.0;
            self.set_anchor(start);
            self.scrobble = None;
            if self.player.is_some() {
                self.send(PlayerCmd::Stop);
            }
            return Ok(());
        }
        let Some(media) = self.media(self.queue.index(), start) else {
            // No account yet: the daemon hands it over at connect.
            return Err(if self.queue.is_empty() {
                "bad_request"
            } else {
                "offline"
            });
        };
        self.restore_at = None;
        self.queue.accept_current();
        if self.player.is_some() && self.headers_of(self.queue.index()) != self.player_setup.0 {
            // Another account's headers: mpv starts again with them.
            self.player = None;
        }
        if self.player_error.is_some() {
            // No mpv to pretend with: remembered for when it is back.
            self.ensure_player();
            self.resume = Some((play, start));
            self.position = start;
            self.duration = 0.0;
            self.set_anchor(start);
            return Err("player");
        }
        let next = self.next_media();
        self.pending_load = Some(media.token);
        self.send(PlayerCmd::Load {
            media,
            next,
            paused: !play,
        });
        self.loaded = true;
        self.playing = play;
        self.position = start;
        self.duration = 0.0;
        self.set_anchor(start);
        self.scrobble = None;
        Ok(())
    }

    pub(super) fn after_queue_change(&mut self) {
        if self.loaded {
            let next = self.next_media();
            self.send(PlayerCmd::SetNext(next));
        }
    }

    pub(super) fn on_player(&mut self, e: PlayerEvent) {
        match e {
            PlayerEvent::Ready => {
                self.player_error = None;
                if let Some((play, at)) = self.resume.take() {
                    let _ = self.load_current(play, at);
                }
            }
            PlayerEvent::Died(why) => {
                if self.preloading {
                    self.preloading = false;
                    self.end_preload();
                    // mpv comes back playing, as the take-over meant to.
                    self.playing = true;
                }
                if self.loaded {
                    let at = self.position_now();
                    self.resume = Some((self.playing, at));
                    self.position = at;
                    self.set_anchor(at);
                }
                self.loaded = false;
                self.playing = false;
                self.pending_load = None;
                if let Some(s) = &mut self.scrobble {
                    s.pause();
                }
                self.player_error = Some(why);
                eprintln!("music: mpv not running ({}); retrying", why.as_str());
            }
            PlayerEvent::Started(uid) => {
                let Some(i) = self.queue.position_of(uid) else {
                    return;
                };
                self.queue.set_index(i);
                self.loaded = true;
                self.auto_started();
                if self.pending_load.take() != Some(uid) {
                    self.position = 0.0;
                    self.duration = 0.0;
                }
                let p = self.position;
                self.set_anchor(p);
                self.start_scrobble();
                let next = self.next_media();
                self.send(PlayerCmd::SetNext(next));
            }
            PlayerEvent::Position(p) => {
                self.position = p;
                if self.loaded && (p - self.position_now()).abs() > JUMP_S {
                    self.set_anchor(p);
                    self.seeked = Some((p * 1e6) as i64);
                }
            }
            PlayerEvent::Duration(d) => {
                if d.is_finite() && d > 0.0 {
                    self.duration = d;
                    if let Some(s) = &mut self.scrobble
                        && s.need.is_none()
                        && !s.done
                    {
                        s.need = Scrobble::need(d);
                    }
                }
            }
            PlayerEvent::Paused(paused) => {
                // While taking over these are about the paused load, and late
                // ones would pass for the playing to come.
                if self.loaded && !self.preloading && self.playing == paused {
                    self.mark_playing(!paused);
                }
            }
            PlayerEvent::Idle => {
                if self.loaded && self.spoken.opened.is_some() {
                    // A book or an episode played to its end: finished;
                    // the next entry, if any, from where it was.
                    self.close_session(true);
                    if let Some(i) = self.queue.next_index(false) {
                        self.queue.set_index(i);
                        let _ = self.load_current(true, 0.0);
                    } else {
                        self.ended();
                    }
                } else if self.loaded {
                    self.auto.ran_out = self.auto.on;
                    self.ended();
                }
            }
            PlayerEvent::Failed(_) => eprintln!("music: a track could not be played"),
            // mpv has the stream ready (after a load or seek).
            PlayerEvent::Restarted => {
                if self.preloading {
                    self.preloading = false;
                    if let Some((p, at)) = self.preload {
                        let now = handover::position(p, at, self.now());
                        let _ = self.seek(now);
                    }
                    let _ = self.set_playing(true);
                    self.end_preload();
                }
            }
        }
    }

    /// The takeover is done (or failed): the old player may stop.
    pub(super) fn end_preload(&mut self) {
        self.preload = None;
        handover::release(&self.dir);
    }
}
