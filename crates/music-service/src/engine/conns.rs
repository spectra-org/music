//! Connections: lines from the daemon (or a foreign link version) and the
//! replies to them.

use super::*;

impl Engine {
    pub(super) fn on_in(&mut self, i: In) {
        match i {
            In::Open(id, tx) => {
                self.conns.insert(id, tx);
            }
            In::Closed(id) => {
                self.conns.remove(&id);
                self.foreign.remove(&id);
                if self.daemon == Some(id) {
                    self.daemon = None;
                }
            }
            In::Line(id, m) => self.on_line(id, *m),
        }
    }

    pub(super) fn on_line(&mut self, conn: u64, m: ToPlayer) {
        if self.foreign.contains(&conn) && !matches!(m, ToPlayer::Quit { .. }) {
            return;
        }
        let reply = |e: &Engine, m: FromPlayer| {
            if let Some(tx) = e.conns.get(&conn) {
                let _ = tx.send(m);
            }
        };
        match m {
            ToPlayer::Hello { v } => {
                reply(
                    self,
                    FromPlayer::Hello {
                        v: link::VERSION,
                        pid: std::process::id(),
                        build: link::build_id(),
                    },
                );
                if v == link::VERSION {
                    self.daemon = Some(conn);
                    self.last_sent = None;
                    self.asked_cover = None;
                    // A request to an earlier daemon may be lost.
                    self.auto.pending = false;
                    self.auto.asked = None;
                } else {
                    eprintln!(
                        "music: player: a daemon with link v{v} (this player: v{}); waiting for its quit",
                        link::VERSION
                    );
                    self.foreign.insert(conn);
                }
            }
            ToPlayer::Accounts { list } => self.set_accounts(list),
            ToPlayer::Hidden { on } => self.hidden = on,
            ToPlayer::Act { id, action } => {
                let r = self.on_act(&action);
                reply(self, done(id, r));
            }
            ToPlayer::Play {
                id,
                tracks,
                start,
                shuffle,
            } => {
                let r = self.play(tracks, start, shuffle);
                reply(self, done(id, r));
            }
            ToPlayer::Add { id, tracks, next } => {
                let r = self.add(tracks, next);
                reply(self, done(id, r));
            }
            ToPlayer::Queue { id } => reply(
                self,
                FromPlayer::Queue {
                    id,
                    tracks: self
                        .queue
                        .entries()
                        .iter()
                        .map(|e| WireTrack::of(&e.track))
                        .collect(),
                    index: self.queue.index(),
                },
            ),
            ToPlayer::Starred { track, on } => {
                for t in self.queue.tracks_mut() {
                    if t.item.id == track {
                        t.item.starred = on;
                    }
                }
            }
            ToPlayer::Cover { .. } => {}
            ToPlayer::Autoplay { enable, history } => self.autoplay_config(enable, history),
            ToPlayer::Spoken {
                smart_rewind,
                rewind_max_s,
            } => {
                self.spoken.rewind = kinds::rewind::Rewind {
                    on: smart_rewind,
                    max_s: rewind_max_s as f64,
                };
            }
            ToPlayer::ServerProgress { list } => self.on_server_progress(&list),
            ToPlayer::Auto { tracks } => self.on_auto(tracks),
            ToPlayer::Next { after, track } => self.on_next_episode(after, track),
            ToPlayer::Quit { handover } => {
                if !handover && self.daemon != Some(conn) {
                    // `spectra music quit`: the daemon must not start it again.
                    self.to_daemon(FromPlayer::Bye);
                }
                eprintln!(
                    "music: player: {}",
                    if handover {
                        "handing over to a new player"
                    } else {
                        "quit"
                    }
                );
                if handover && self.is_playing() && self.loaded && self.player.is_some() {
                    handover::mark(&self.dir);
                    self.linger = true;
                }
                self.save_final(handover);
                self.quit = true;
            }
        }
    }
}

fn done(id: u64, r: Result<(), &str>) -> FromPlayer {
    FromPlayer::Done {
        id,
        error: r.err().map(Into::into),
    }
}
