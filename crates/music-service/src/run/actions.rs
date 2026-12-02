//! `music_action` requests: dispatch, tracks resolved for `play` /
//! `queue_add`, and starring.

use super::*;

impl Worker {
    pub(super) fn on_action(&mut self, bus: &Bus, id: u64, a: MusicActionReq) {
        // The accounts manager works with no account in use too.
        if self.on_account_action(bus, id, &a) {
            return;
        }
        if !self.cfg.enable || self.accounts.is_empty() {
            return self.done(bus, id, &a.req, Err(self.unavailable()));
        }
        let r = match a.action.as_str() {
            "play" | "queue_add" => return self.resolve(bus, id, a),
            "star" => return self.star(bus, id, a),
            "mark_played" => return self.mark_played(bus, id, a),
            "continue_hide" | "progress_reset" => return self.edit_progress(bus, id, a),
            "podcast_order" => self.set_podcast_order(a.id.as_deref(), a.mode.as_deref()),
            // A series' order by hand; saved to the server on request.
            "series_order" => self.set_series_order(a.id.as_deref(), &a.items),
            "series_save" => return self.save_series(bus, id, a),
            "mix" => return self.mix(bus, id, a),
            // Explicit items shown or hidden, at once.
            "explicit" => self.set_explicit(a.mode.as_deref()),
            // A new player takes over now and carries on playing.
            "player_restart" => match &self.link {
                Link::Up(t) => {
                    eprintln!("music: player restart asked for; handing over");
                    let _ = t.send(ToPlayer::Quit { handover: true });
                    self.may_spawn.store(true, Ordering::Relaxed);
                    Ok(())
                }
                _ => Err("player"),
            },
            // A sync of every account now (or once connected); `mode`
            // "full" fetches everything again.
            "sync" => {
                self.refetch |= a.mode.as_deref() == Some("full");
                self.sync_all();
                if self.syncing || self.source.is_some() || self.connecting {
                    Ok(())
                } else {
                    Err(self.unavailable())
                }
            }
            // Transport and queue: the player's.
            "toggle" | "pause" | "resume" | "next" | "prev" | "stop" | "seek" | "volume"
            | "shuffle" | "repeat" | "jump" | "queue_remove" | "queue_move" | "queue_clear"
            | "autoplay" | "skip_back" | "skip_forward" | "chapter" => {
                return self.act_player(id, a);
            }
            _ => Err("bad_request"),
        };
        self.done(bus, id, &a.req, r);
    }

    /// Tracks for `play` / `queue_add`: from what replies showed, else from
    /// the server (an album's, a playlist's, an artist's albums').
    pub(super) fn resolve(&mut self, bus: &Bus, id: u64, a: MusicActionReq) {
        let ids = a.items.clone();
        let (album, playlist, artist) = (a.album.clone(), a.playlist.clone(), a.artist.clone());
        let whole = album.is_some() || playlist.is_some() || artist.is_some();
        if (ids.is_empty() && !whole) || ids.len() > MAX_ITEMS {
            return self.done(bus, id, &a.req, Err("bad_request"));
        }
        let known: Vec<Option<Track>> = ids
            .iter()
            .map(|i| self.tracks.get(i).cloned().or_else(|| self.spoken_track(i)))
            .collect();
        if !whole && known.iter().all(Option::is_some) {
            let tracks = known.into_iter().flatten().collect();
            return self.on_resolved(bus, id, a, Ok(tracks));
        }
        self.kick();
        let Some(src) = self.source.clone() else {
            return self.done(bus, id, &a.req, Err(self.unavailable()));
        };
        let tx = self.tx.clone();
        spectra_rt::spawn(async move {
            let r: Result<Vec<Track>, Fail> = async {
                if let Some(al) = &album {
                    return Ok(src.album(al).await?.1);
                }
                if let Some(pl) = &playlist {
                    return Ok(src.playlist(pl).await?.1);
                }
                let mut out = Vec::new();
                if let Some(ar) = &artist {
                    for al in src.artist(ar).await?.1 {
                        out.extend(src.album(&al.item.id).await?.1);
                        if out.len() > MAX_ITEMS {
                            break;
                        }
                    }
                    return Ok(out);
                }
                for (i, k) in ids.iter().zip(known) {
                    out.push(match k {
                        Some(t) => t,
                        None => src.track(i).await?,
                    });
                }
                Ok(out)
            }
            .await;
            let _ = tx.send(Msg::Resolved { id, a, r });
        });
    }

    pub(super) fn on_resolved(
        &mut self,
        bus: &Bus,
        id: u64,
        a: MusicActionReq,
        r: Result<Vec<Track>, Fail>,
    ) {
        let tracks = match r {
            Ok(t) => t,
            Err(f) => {
                self.request_failed(&f);
                return self.done(bus, id, &a.req, Err(f.kind()));
            }
        };
        if tracks.is_empty() {
            return self.done(bus, id, &a.req, Err("not_found"));
        }
        self.remember(tracks.clone());
        let tracks: Vec<WireTrack> = tracks.iter().map(WireTrack::of).collect();
        let (play, start, shuffle, next) =
            (a.action == "play", a.start.unwrap_or(0), a.shuffle, a.next);
        self.ask_player(Pending::Action { id, req: a.req }, |id| {
            if play {
                ToPlayer::Play {
                    id,
                    tracks,
                    start,
                    shuffle,
                }
            } else {
                ToPlayer::Add { id, tracks, next }
            }
        });
    }

    pub(super) fn star(&mut self, bus: &Bus, id: u64, a: MusicActionReq) {
        let (Some(target), Some(on)) = (a.id.clone(), a.on) else {
            return self.done(bus, id, &a.req, Err("bad_request"));
        };
        let kind = match a.kind.as_deref() {
            None | Some("track") => StarKind::Track,
            Some("album") => StarKind::Album,
            Some("artist") => StarKind::Artist,
            Some(_) => return self.done(bus, id, &a.req, Err("bad_request")),
        };
        self.kick();
        let Some(src) = self.source.clone() else {
            return self.done(bus, id, &a.req, Err(self.unavailable()));
        };
        let (tx, req) = (self.tx.clone(), a.req.clone());
        spectra_rt::spawn(async move {
            let r = src.star(&target, kind, on).await.map_err(Fail::from);
            let _ = tx.send(Msg::Starred {
                id,
                req,
                target,
                kind,
                on,
                r,
            });
        });
    }

    pub(super) fn on_starred(
        &mut self,
        bus: &Bus,
        id: u64,
        req: Option<String>,
        (target, kind, on): (String, StarKind, bool),
        r: Result<(), Fail>,
    ) {
        if let Err(f) = r {
            return self.done(bus, id, &req, Err(f.kind()));
        }
        let now = self.now();
        self.lib
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .star(&target, kind, on, now);
        if let Some(t) = self.tracks.get_mut(&target) {
            t.item.starred = on;
        }
        if kind == StarKind::Track {
            self.send_player(ToPlayer::Starred { track: target, on });
        }
        self.done(bus, id, &req, Ok(()));
    }
}
