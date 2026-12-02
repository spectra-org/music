//! Requests from the bus: `music_list` answered from the store or the
//! server, replies and errors, and the track cache for `play` by id.

use super::*;

impl Worker {
    pub(super) fn remember(&mut self, tracks: Vec<Track>) {
        if self.tracks.len() > TRACK_CACHE {
            self.tracks.clear();
        }
        for t in tracks {
            self.tracks.insert(t.item.id.clone(), t);
        }
    }

    pub(super) fn reply(&self, bus: &Bus, id: u64, r: MusicReply) {
        bus.publish(Event::MusicReply {
            id,
            reply: Arc::new(r),
        });
    }

    pub(super) fn list_error(&self, bus: &Bus, id: u64, req: &MusicListReq, e: &str) {
        self.reply(
            bus,
            id,
            MusicReply::Result(MusicResult {
                req: req.req.clone(),
                kind: req.kind.clone(),
                error: Some(e.into()),
                ..Default::default()
            }),
        );
    }

    pub(super) fn done(&self, bus: &Bus, id: u64, req: &Option<String>, r: Result<(), &str>) {
        if let Some(req) = req {
            self.reply(
                bus,
                id,
                MusicReply::Done(MusicDone {
                    req: req.clone(),
                    ok: r.is_ok(),
                    error: r.err().map(Into::into),
                }),
            );
        }
    }

    pub(super) fn on_request(&mut self, bus: &Bus, id: u64, request: &MusicRequest) {
        match request {
            MusicRequest::List(l) => {
                let mut l = l.clone();
                self.scope_list(&mut l);
                if l.kind == "continue" {
                    // The app shows Continue listening: as the provider has it.
                    self.progress_soon();
                }
                self.on_list(bus, id, l)
            }
            MusicRequest::Action(a) => {
                let mut a = a.clone();
                self.scope_action(&mut a);
                self.on_action(bus, id, a)
            }
        }
    }

    /// The configured accounts, for ids.
    pub(super) fn scope(&self) -> Scope {
        Scope::new(self.accounts.iter().map(|a| a.name.clone()))
    }

    /// Unscoped ids (a layout section, a config `source`, a client
    /// that kept them) become the default account's.
    fn scope_list(&self, l: &mut MusicListReq) {
        let s = self.scope();
        if l.kind != "albums" && l.kind != "genres" {
            l.id = l.id.as_deref().map(|i| s.normalize(i));
        }
    }

    fn scope_action(&self, a: &mut MusicActionReq) {
        let s = self.scope();
        let n = |v: &mut Option<String>| *v = v.as_deref().map(|i| s.normalize(i));
        n(&mut a.album);
        n(&mut a.playlist);
        n(&mut a.artist);
        n(&mut a.id);
        for i in &mut a.items {
            *i = s.normalize(i);
        }
    }

    pub(super) fn on_list(&mut self, bus: &Bus, id: u64, req: MusicListReq) {
        if !self.cfg.enable || self.accounts.is_empty() {
            return self.list_error(bus, id, &req, self.unavailable());
        }
        if req.kind == "lyrics" {
            return self.on_lyrics(bus, id, req);
        }
        if req.kind == "queue" {
            // The player's; covers added on the way back.
            return self.ask_player(Pending::Queue { id, req }, |id| ToPlayer::Queue { id });
        }
        // One account's view; unknown: a bad request.
        let only = req.account.clone().filter(|a| !a.is_empty());
        if only.as_ref().is_some_and(|a| !self.scope().knows(a)) {
            return self.list_error(bus, id, &req, "bad_request");
        }
        // One library's spoken items (separate_libraries).
        let library = req
            .library
            .clone()
            .filter(|l| !l.is_empty() && l.len() <= 256);
        let job = match list_job(&req, &self.cfg.home) {
            Ok(j) => j,
            Err(e) => return self.list_error(bus, id, &req, e),
        };
        self.kick();
        let src = self.source.clone();
        let src = src.map(|s| match &only {
            Some(a) => Arc::new(s.only(Some(a))),
            None => s,
        });
        let use_store = !self.lib_empty();
        let seed = match lists::random_page(&job) {
            Some(0) => {
                self.random_seed = self
                    .random_seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(self.now() | 1);
                self.random_seed
            }
            Some(_) => self.random_seed,
            None => self.home_seed,
        };
        let unavailable = self.unavailable();
        let (tx, lib) = (self.tx.clone(), self.lib.clone());
        // Synced: what the server answers for a missing item is kept.
        let keep_lib = self.lib_stats.synced_at.is_some().then(|| lib.clone());
        spectra_rt::spawn(async move {
            let (job, stored) = if use_store {
                spectra_rt::spawn_blocking(move || {
                    let mut l = lib.lock().unwrap_or_else(|e| e.into_inner());
                    l.set_only(only);
                    l.set_library(library);
                    let r = job.stored(&l, seed);
                    l.set_only(None);
                    l.set_library(None);
                    (job, r)
                })
                .await
                .unwrap_or_else(|_| panic!("library query panicked"))
            } else {
                (job, None)
            };
            let r = match (stored, src) {
                (Some(l), _) => Ok(l),
                (None, Some(s)) => match (job.run_keeps(), keep_lib) {
                    (true, Some(lib)) => {
                        let kind = job.clone();
                        let r = job.run(s).await;
                        match r {
                            Ok(l) => spectra_rt::spawn_blocking(move || {
                                let mut db = lib.lock().unwrap_or_else(|e| e.into_inner());
                                if let Err(e) = lists::keep(&kind, &l, &mut db) {
                                    eprintln!("music: library store: {e}");
                                }
                                Ok(l)
                            })
                            .await
                            .unwrap_or(Err(Fail::Store)),
                            e => e,
                        }
                    }
                    _ => job.run(s).await,
                },
                (None, None) => Err(Fail::Unavailable(unavailable)),
            };
            let _ = tx.send(Msg::Listed { id, req, r });
        });
    }

    /// The store has nothing to answer from yet (never synced).
    pub(super) fn lib_empty(&self) -> bool {
        self.lib_stats.albums == 0 && self.lib_stats.synced_at.is_none()
    }

    pub(super) fn on_listed(
        &mut self,
        bus: &Bus,
        id: u64,
        req: MusicListReq,
        r: Result<Listing, Fail>,
    ) {
        let l = match r {
            Ok(l) => {
                if !l.stored && self.status != "ok" && self.source.is_some() {
                    self.status = "ok";
                    self.error = None;
                }
                l
            }
            Err(f) => {
                self.request_failed(&f);
                return self.list_error(bus, id, &req, f.kind());
            }
        };
        self.remember(l.tracks);
        let head = l.head.and_then(|h| self.finish(vec![h]).pop());
        let mut items: Vec<MusicEntry> = self
            .finish(l.items)
            .into_iter()
            .map(MusicEntry::Item)
            .collect();
        for (shelf, entries) in l.shelves {
            let shelf_items = self.finish(entries);
            items.push(MusicEntry::Shelf {
                shelf,
                items: shelf_items,
            });
        }
        let r = MusicResult {
            req: req.req,
            ok: true,
            error: None,
            kind: req.kind,
            title: l.title,
            head,
            items,
            total: None,
            more: l.more,
            index: None,
            lyrics: None,
        };
        self.reply(bus, id, MusicReply::Result(r));
    }
}
