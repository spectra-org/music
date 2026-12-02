//! Actions: what the daemon and MPRIS ask for (play, add, toggle, skip,
//! prev, seek, volume, shuffle, repeat, queue edits).

use super::*;

impl Engine {
    pub(super) fn on_act(&mut self, a: &MusicActionReq) -> Result<(), &'static str> {
        if self.preloading && matches!(a.action.as_str(), "toggle" | "pause" | "stop") {
            // Paused while taking over: it stays paused where it is.
            self.preloading = false;
            self.end_preload();
            if a.action != "stop" {
                return Ok(());
            }
        }
        match a.action.as_str() {
            "toggle" => self.toggle(),
            "pause" => self.set_playing(false),
            "resume" => self.set_playing(true),
            "next" => {
                self.auto_skipped();
                self.skip()
            }
            "prev" => self.prev(),
            "stop" => {
                self.stop();
                Ok(())
            }
            "seek" => match a.position {
                Some(p) if p.is_finite() => self.seek(p),
                _ => Err("bad_request"),
            },
            "volume" => match a.value {
                Some(v) if v.is_finite() => {
                    self.set_volume(v.clamp(0.0, 100.0).round() as u8);
                    Ok(())
                }
                _ => Err("bad_request"),
            },
            "shuffle" => match a.on {
                Some(on) => {
                    self.set_shuffle(on);
                    Ok(())
                }
                None => Err("bad_request"),
            },
            "repeat" => match a.mode.as_deref().and_then(Repeat::parse) {
                Some(m) => {
                    self.set_repeat(m);
                    Ok(())
                }
                None => Err("bad_request"),
            },
            "jump" => match a.index {
                Some(i) if self.queue.set_index(i) => self.load_current(true, 0.0),
                _ => Err("bad_request"),
            },
            "skip_back" => self.skip_by(false),
            "skip_forward" => self.skip_by(true),
            "chapter" => self.chapter(a),
            "autoplay" => match a.on {
                Some(on) => {
                    self.set_autoplay(on);
                    Ok(())
                }
                None => Err("bad_request"),
            },
            "queue_remove" => match a.index.and_then(|i| {
                self.auto_removed(i);
                self.queue.remove(i)
            }) {
                Some(was_current) => {
                    if self.queue.is_empty() {
                        self.stop();
                    } else if was_current && self.loaded {
                        let play = self.playing;
                        let _ = self.load_current(play, 0.0);
                    } else {
                        self.after_queue_change();
                    }
                    Ok(())
                }
                None => Err("bad_request"),
            },
            "queue_move" => match (a.from, a.to) {
                (Some(f), Some(t)) if self.queue.move_entry(f, t) => {
                    self.after_queue_change();
                    Ok(())
                }
                _ => Err("bad_request"),
            },
            "queue_clear" => {
                self.queue.clear();
                self.after_queue_change();
                Ok(())
            }
            _ => Err("bad_request"),
        }
    }

    pub(super) fn play(
        &mut self,
        tracks: Vec<WireTrack>,
        start: usize,
        shuffle: Option<bool>,
    ) -> Result<(), &'static str> {
        if tracks.is_empty() {
            return Err("bad_request");
        }
        let start = start.min(tracks.len() - 1);
        let tracks: Vec<Track> = tracks.into_iter().map(WireTrack::into_track).collect();
        // One kind at a time: another kind's queue is kept aside.
        let kind = kinds::switch::kind_of(&tracks).ok_or("bad_request")?;
        let at = self.position_now();
        if self.stash.before(&self.queue, at, kind) {
            self.save();
        }
        self.queue.replace(tracks, start, shuffle);
        if shuffle.is_some() {
            self.save();
        }
        self.load_current(true, 0.0)
    }

    pub(super) fn add(&mut self, tracks: Vec<WireTrack>, next: bool) -> Result<(), &'static str> {
        if tracks.is_empty() {
            return Err("bad_request");
        }
        let tracks: Vec<Track> = tracks.into_iter().map(WireTrack::into_track).collect();
        let kind = kinds::switch::kind_of(&tracks).ok_or("bad_request")?;
        if !self.queue.is_empty() && kind != kinds::switch::queue_kind(&self.queue) {
            // Another kind: it plays instead, the queue kept aside.
            let n = tracks.into_iter().map(|t| WireTrack::of(&t)).collect();
            return self.play(n, 0, None);
        }
        let was_empty = self.queue.is_empty();
        self.queue.add(tracks, next);
        if was_empty {
            self.load_current(true, 0.0)
        } else {
            self.after_queue_change();
            Ok(())
        }
    }

    pub(super) fn set_shuffle(&mut self, on: bool) {
        if on != self.queue.shuffle() {
            // Suggestions come again after, never shuffled in.
            self.drop_auto();
        }
        self.queue.set_shuffle(on);
        self.after_queue_change();
        self.save();
    }

    pub(super) fn set_repeat(&mut self, m: Repeat) {
        if m != Repeat::Off {
            self.drop_auto();
        }
        self.queue.repeat = m;
        self.after_queue_change();
        self.save();
    }

    pub(super) fn set_playing(&mut self, play: bool) -> Result<(), &'static str> {
        if !self.loaded {
            if let Some(o) = &mut self.spoken.opening {
                // A session still opening: it starts as asked now.
                o.1 = play;
                return Ok(());
            }
            if !play {
                if let Some(r) = &mut self.resume {
                    r.0 = false;
                }
                return Ok(());
            }
            let at = self.restore_at.unwrap_or(0.0);
            return self.load_current(true, at);
        }
        if !play {
            self.spoken.checking = None;
        }
        if self.playing != play {
            if play && self.current_spoken().is_some() {
                // The provider's position and smart rewind first (resume.rs).
                self.resume_spoken();
                return Ok(());
            }
            self.send(PlayerCmd::Pause(!play));
            self.mark_playing(play);
        }
        Ok(())
    }

    pub(super) fn mark_playing(&mut self, play: bool) {
        let p = self.position_now();
        self.playing = play;
        self.set_anchor(p);
        self.mark_local(play);
        if let Some(s) = &mut self.scrobble {
            if play { s.resume() } else { s.pause() }
        }
        if !play {
            self.report_now();
        }
    }

    pub(super) fn toggle(&mut self) -> Result<(), &'static str> {
        if self.spoken.checking.take().is_some() {
            // A resume still asking the provider: stays paused.
            return Ok(());
        }
        let play = !(self.loaded && self.playing);
        self.set_playing(play)
    }

    pub(super) fn skip(&mut self) -> Result<(), &'static str> {
        match self.queue.next_index(false) {
            Some(i) => {
                let play = !self.loaded || self.playing;
                self.queue.set_index(i);
                self.load_current(play, 0.0)
            }
            None => Ok(()),
        }
    }

    pub(super) fn prev(&mut self) -> Result<(), &'static str> {
        if self.loaded && self.position_now() > PREV_RESTARTS_S {
            return self.seek(0.0);
        }
        match self.queue.prev_index() {
            Some(i) => {
                let play = !self.loaded || self.playing;
                self.queue.set_index(i);
                self.load_current(play, 0.0)
            }
            None if self.loaded => self.seek(0.0),
            None => self.load_current(true, 0.0),
        }
    }

    pub(super) fn seek(&mut self, p: f64) -> Result<(), &'static str> {
        if !self.loaded {
            return Err("bad_request");
        }
        let p = p.max(0.0);
        self.send(PlayerCmd::Seek(p));
        self.position = p;
        self.set_anchor(p);
        self.seeked = Some((p * 1e6) as i64);
        // Moved here: this device's position is the newest.
        let playing = self.playing;
        self.mark_local(playing);
        self.report_now();
        Ok(())
    }

    pub(super) fn set_volume(&mut self, v: u8) {
        if v != self.volume {
            self.volume = v;
            if self.player.is_some() {
                self.send(PlayerCmd::Volume(v));
            }
            self.save();
        }
    }

    pub(super) fn stop(&mut self) {
        self.spoken.opening = None;
        self.close_session(false);
        if self.loaded {
            self.send(PlayerCmd::Stop);
        }
        self.ended();
    }

    pub(super) fn ended(&mut self) {
        self.resume = None;
        self.loaded = false;
        self.playing = false;
        self.position = 0.0;
        self.set_anchor(0.0);
        if let Some(s) = &mut self.scrobble {
            s.pause();
        }
        // Another kind ran out: the music queue comes back, paused.
        if let Some(s) = self.stash.take_back(kinds::switch::queue_kind(&self.queue)) {
            let tracks = s.queue.into_iter().map(WireTrack::into_track).collect();
            self.queue.restore(tracks, s.index, s.shuffle);
            self.restore_at = Some(s.position);
            self.position = s.position;
            self.set_anchor(s.position);
            self.save();
        }
    }

    pub(super) fn on_mpris(&mut self, c: mpris::Cmd) {
        let _ = match c {
            mpris::Cmd::Raise => {
                self.to_daemon(FromPlayer::Raise);
                Ok(())
            }
            mpris::Cmd::PlayPause => self.toggle(),
            mpris::Cmd::Play => self.set_playing(true),
            mpris::Cmd::Pause => self.set_playing(false),
            mpris::Cmd::Stop => {
                self.stop();
                Ok(())
            }
            mpris::Cmd::Next => self.skip(),
            mpris::Cmd::Previous => self.prev(),
            mpris::Cmd::Seek(off) => {
                let p = self.position_now() + off as f64 / 1e6;
                self.seek(p)
            }
            mpris::Cmd::SetPosition(track, us) => {
                let cur = self.queue.current().map(|e| mpris::track_path(e.uid));
                if cur.as_deref() == Some(track.as_str()) && us >= 0 {
                    self.seek(us as f64 / 1e6)
                } else {
                    Ok(())
                }
            }
            mpris::Cmd::Volume(v) => {
                if v.is_finite() {
                    self.set_volume((v.clamp(0.0, 1.0) * 100.0).round() as u8);
                }
                Ok(())
            }
            mpris::Cmd::Shuffle(on) => {
                self.set_shuffle(on);
                Ok(())
            }
            mpris::Cmd::Loop(l) => {
                match l.as_str() {
                    "None" => self.set_repeat(Repeat::Off),
                    "Track" => self.set_repeat(Repeat::One),
                    "Playlist" => self.set_repeat(Repeat::All),
                    _ => {}
                }
                Ok(())
            }
        };
    }
}
