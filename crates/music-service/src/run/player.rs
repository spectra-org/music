//! The player process from the worker's side: requests to it, the
//! backlog while it is down, and what it says back.

use super::*;

impl Worker {
    /// To the player if it is up; else dropped (it gets the current
    /// account and hidden at connect).
    pub(super) fn send_player(&self, m: ToPlayer) {
        if let Link::Up(t) = &self.link {
            let _ = t.send(m);
        }
    }

    /// A request with an answer: to the player, or kept until it is up
    /// (started if it isn't running; `BACKLOG_WAIT` at most).
    pub(super) fn ask_player(&mut self, p: Pending, m: impl FnOnce(u64) -> ToPlayer) {
        self.next_id += 1;
        let id = self.next_id;
        self.pending.insert(id, p);
        let m = m(id);
        match &self.link {
            Link::Up(t) => {
                let _ = t.send(m);
            }
            _ => {
                self.backlog.push(m);
                self.backlog_at.get_or_insert_with(Instant::now);
                if !self.may_spawn.swap(true, Ordering::Relaxed) {
                    let _ = self.wake.send(());
                }
            }
        }
    }

    pub(super) fn act_player(&mut self, bus_id: u64, a: MusicActionReq) {
        let req = a.req.clone();
        self.ask_player(Pending::Action { id: bus_id, req }, |id| ToPlayer::Act {
            id,
            action: a,
        });
    }

    /// Every waiting request fails with `player`.
    pub(super) fn fail_pending(&mut self, bus: &Bus) {
        self.backlog.clear();
        self.backlog_at = None;
        for (_, p) in std::mem::take(&mut self.pending) {
            match p {
                Pending::Action { id, req } => self.done(bus, id, &req, Err("player")),
                Pending::Queue { id, req } => self.list_error(bus, id, &req, "player"),
            }
        }
    }

    pub(super) fn on_link_up(&mut self, t: UnboundedSender<ToPlayer>) {
        let _ = t.send(ToPlayer::Hello { v: link::VERSION });
        self.link = Link::Hello(t);
    }

    pub(super) fn on_link_down(&mut self, bus: &Bus) {
        self.link = Link::Down;
        self.player = None;
        self.player_error = None;
        self.player_covers.clear();
        // What was sent and not answered is lost; what waits for a start stays.
        let waiting: HashSet<u64> = self.backlog.iter().filter_map(link_id).collect();
        let lost: Vec<u64> = self
            .pending
            .keys()
            .filter(|k| !waiting.contains(k))
            .copied()
            .collect();
        for k in lost {
            match self.pending.remove(&k) {
                Some(Pending::Action { id, req }) => self.done(bus, id, &req, Err("player")),
                Some(Pending::Queue { id, req }) => self.list_error(bus, id, &req, "player"),
                None => {}
            }
        }
    }

    pub(super) fn on_player_msg(&mut self, bus: &Bus, m: FromPlayer) {
        match m {
            FromPlayer::Hello { v, pid, build } => {
                let t = match std::mem::replace(&mut self.link, Link::Down) {
                    Link::Hello(t) | Link::Up(t) => t,
                    Link::Down => return,
                };
                if hand_over(v, &build, &link::build_id(), self.cfg.player_handover) {
                    // Another link version (or, with player_handover =
                    // "build", another build): it saves and quits, ours
                    // starts and carries on.
                    eprintln!(
                        "music: player {pid} is from another build (link v{v}, this daemon v{}); handing over",
                        link::VERSION
                    );
                    let _ = t.send(ToPlayer::Quit { handover: true });
                    self.may_spawn.store(true, Ordering::Relaxed);
                    return;
                }
                if !self.creds.is_empty() {
                    let _ = t.send(ToPlayer::Accounts {
                        list: self.creds.clone(),
                    });
                }
                let hidden = self.hidden();
                let _ = t.send(ToPlayer::Hidden { on: hidden });
                self.hidden_sent = Some(hidden);
                let _ = t.send(self.autoplay_msg());
                let _ = t.send(self.spoken_msg());
                for m in self.backlog.drain(..) {
                    let _ = t.send(m);
                }
                self.backlog_at = None;
                self.link = Link::Up(t);
            }
            FromPlayer::State {
                player,
                error,
                autoplay,
            } => {
                self.autoplay_on = autoplay;
                self.player = player.map(|p| *p);
                self.player_error = error;
                self.prefetch_lyrics();
            }
            FromPlayer::Progress { id, progress } => self.on_spoken_progress(&id, &progress),
            FromPlayer::Done { id, error } => {
                if let Some(Pending::Action { id, req }) = self.pending.remove(&id) {
                    self.done(bus, id, &req, error.as_deref().map_or(Ok(()), Err));
                }
            }
            FromPlayer::Queue { id, tracks, index } => {
                if let Some(Pending::Queue { id, req }) = self.pending.remove(&id) {
                    let entries = tracks
                        .into_iter()
                        .map(|t| track_entry(t.into_track()))
                        .collect();
                    let items = self.finish(entries);
                    let r = MusicResult {
                        req: req.req.clone(),
                        ok: true,
                        kind: req.kind.clone(),
                        items: items.into_iter().map(MusicEntry::Item).collect(),
                        index: Some(index),
                        ..Default::default()
                    };
                    self.reply(bus, id, MusicReply::Result(r));
                }
            }
            FromPlayer::WantCover { cover_id, item } => {
                if covers::cached(&self.covers_dir, &cover_id).is_some() {
                    self.send_player(ToPlayer::Cover { cover_id });
                } else {
                    self.player_covers.insert(cover_id.clone());
                    self.want_cover(&cover_id, Some(&item));
                }
            }
            FromPlayer::Played { album, track } => {
                // The store follows at once (recently and most played).
                let now = self.now();
                self.lib.lock().unwrap_or_else(|e| e.into_inner()).played(
                    &album,
                    track.as_deref(),
                    now,
                );
            }
            FromPlayer::WantAuto {
                seeds,
                exclude,
                after,
                count,
            } => self.on_want_auto(seeds, exclude, after, count),
            FromPlayer::WantNext { after } => self.on_want_next(after),
            FromPlayer::Raise => bus.publish(Event::MusicRaise),
            FromPlayer::Bye => {
                eprintln!("music: player quit; started again by the next play");
                self.may_spawn.store(false, Ordering::Relaxed);
            }
        }
    }
}
