//! The module's entry: the worker set up, then its loop over bus events,
//! task results and timers.

use super::*;

/// The module: `dir` is `<state>/music` (library.db, covers/; the player
/// keeps player.json there).
pub fn run(
    bus: Bus,
    cfg: Config,
    deps: Deps,
    dir: PathBuf,
) -> impl std::future::Future<Output = anyhow::Result<()>> {
    let mut rx = bus.subscribe();
    // Always a merged config: one read without the overlay (tests,
    // an older caller) is merged with none, so in-place changes compare.
    let cfg = if cfg.catalog.is_empty() && !cfg.accounts.is_empty() {
        spectra_music_core::config::overlay::applied(&cfg, &Default::default())
    } else {
        cfg
    };
    async move {
        let (tx, mut jobs) = mpsc::unbounded_channel::<Msg>();
        let covers_dir = dir.join("covers");
        let accounts = if cfg.enable {
            cfg.accounts.clone()
        } else {
            Vec::new()
        };
        // The stored library first: lists answer from it at once.
        let lib = if !accounts.is_empty() {
            let path = dir.join("library.db");
            let default = accounts.first().map(|a| a.name.clone());
            spectra_rt::spawn_blocking(move || Library::open_for(&path, default.as_deref()))
                .await
                .ok()
                .and_then(|r| {
                    r.map_err(|e| eprintln!("music: library store: {e}; kept in memory only"))
                        .ok()
                })
                .unwrap_or_else(Library::memory)
        } else {
            Library::memory()
        };
        let mut lib = lib;
        lib.set_separate(
            accounts
                .iter()
                .flat_map(|a| {
                    a.separate_libraries
                        .iter()
                        .map(|e| (a.name.clone(), e.clone()))
                })
                .collect(),
        );
        // Hidden in the app: out of every list before a sync drops them.
        lib.set_hidden(
            accounts
                .iter()
                .flat_map(|a| a.hide_libraries.iter().map(|e| (a.name.clone(), e.clone())))
                .collect(),
        );
        // Accounts turned off in the app leave every list at once.
        if spectra_music_core::config::overlay::entries(&cfg)
            .iter()
            .any(|e| !e.enabled)
            && !accounts.is_empty()
        {
            let names: Vec<String> = accounts.iter().map(|a| a.name.clone()).collect();
            if let Err(e) = lib.keep_accounts(&names) {
                eprintln!("music: library store: {e}");
            }
        }
        let lib_stats = lib.stats();
        let now = (deps.clock)();
        let may_spawn = Arc::new(AtomicBool::new(!accounts.is_empty()));
        let (wake, wake_rx) = mpsc::unbounded_channel::<()>();
        let link_task = if !accounts.is_empty() {
            spectra_rt::spawn(link_loop(
                deps.host.clone(),
                tx.clone(),
                may_spawn.clone(),
                wake_rx,
            ))
        } else {
            spectra_rt::spawn(stop_player(deps.host.clone()))
        };
        let filters_path = dir.join("filters.json");
        let explicit_shown = explicit::load(&filters_path, cfg.explicit);
        let podcasts_path = dir.join("podcasts.json");
        lib.set_orders(listening::load(&podcasts_path, cfg.podcasts.order));
        // Every account the app lists, also those turned off.
        let catalog = spectra_music_core::config::overlay::entries(&cfg);
        let series_order_path = dir.join("series-order.json");
        lib.set_series_orders(series_order::load(&series_order_path));
        let lyrics_cfg = cfg.lyrics.clone();
        let online = fetch::Online {
            transport: deps.transport.clone(),
            base: deps.lrclib.clone(),
        };
        let mut w = Worker {
            cfg,
            accounts,
            account_info: Vec::new(),
            deps,
            covers_dir,
            tx,
            source: None,
            status: "connecting",
            error: None,
            server: None,
            connecting: false,
            keyring_wait: false,
            failures: 0,
            retry_at: None,
            refused_at: None,
            tracks: HashMap::new(),
            cover_wait: HashMap::new(),
            cover_queue: VecDeque::new(),
            cover_prefetch: VecDeque::new(),
            cover_busy: HashSet::new(),
            cover_jobs: 0,
            no_cover: HashSet::new(),
            cover_failed: HashMap::new(),
            cover_touched: HashSet::new(),
            lib_status: if lib_stats.synced_at.is_some() {
                "ok"
            } else {
                "never"
            },
            lib: Arc::new(Mutex::new(lib)),
            lib_stats,
            syncing: false,
            sync_wanted: None,
            refetch: false,
            next_sync: None,
            progress_at: None,
            progress_read: None,
            progress_reading: false,
            home_seed: now,
            random_seed: now,
            sharing: false,
            last_info: None,
            creds: Vec::new(),
            link: Link::Down,
            backlog: Vec::new(),
            backlog_at: None,
            pending: HashMap::new(),
            next_id: 0,
            player: None,
            player_error: None,
            hidden_sent: None,
            autoplay_on: None,
            player_covers: HashSet::new(),
            may_spawn,
            wake,
            link_task: Some(link_task),
            lyrics: Serve::new(lyrics_cfg, Some(online), lyrics::user_lang()),
            explicit_shown,
            filters_path,
            podcasts_path,
            series_order_path,
            spoken: Default::default(),
            spoken_rev: 0,
            catalog,
            overlay_path: dir.join(spectra_music_core::config::overlay::FILE),
            acc_sync: HashMap::new(),
            acc_counts: HashMap::new(),
            sync_only: None,
            sync_task: None,
            signin: None,
            signin_gen: 0,
            reconnect_after: false,
            check: None,
            check_round: 0,
        };
        w.refresh_spoken();
        w.refresh_counts();
        if !w.accounts.is_empty() {
            w.prune_covers();
            w.plan_first_sync();
        }
        w.connect();
        loop {
            w.publish(&bus);
            let retry = w.retry_at;
            let next_sync = w.next_sync;
            let progress_at = w.progress_at;
            let backlog_end = w.backlog_at.map(|t| t + BACKLOG_WAIT);
            spectra_rt::select! {
                ev = rx.recv() => match ev {
                    Ok(Event::Sharing(b)) => w.sharing = b,
                    Ok(Event::ConfigSoft(c)) => w.apply_soft((*c.0).clone()),
                    Ok(Event::MusicRequest { id, request }) => w.on_request(&bus, id, &request),
                    Ok(_) => continue,
                    Err(RecvError::Lagged(n)) => eprintln!("music: bus lagged, skipped {n} events"),
                    Err(RecvError::Closed) => return Ok(()),
                },
                Some(m) = jobs.recv() => w.on_msg(&bus, m),
                () = sleep_until(retry), if retry.is_some() => w.connect(),
                () = sleep_until(next_sync), if next_sync.is_some() => {
                    w.next_sync = None;
                    w.want_sync(false);
                }
                () = sleep_until(progress_at), if progress_at.is_some() => w.read_progress(),
                () = sleep_until(backlog_end), if backlog_end.is_some() => {
                    eprintln!("music: the player did not come up; requests fail");
                    w.fail_pending(&bus);
                }
            }
        }
    }
}

impl Worker {
    pub(super) fn on_msg(&mut self, bus: &Bus, m: Msg) {
        match m {
            Msg::Connected { r, accounts } => {
                self.on_connected(r, accounts);
                self.pump_covers();
            }
            Msg::Listed { id, req, r } => self.on_listed(bus, id, req, r),
            Msg::Resolved { id, a, r } => self.on_resolved(bus, id, a, r),
            Msg::Starred {
                id,
                req,
                target,
                kind,
                on,
                r,
            } => self.on_starred(bus, id, req, (target, kind, on), r),
            Msg::Marked {
                id,
                req,
                target,
                progress,
                r,
            } => self.on_marked(bus, id, req, target, progress, r),
            Msg::ServerProgress { list } => self.on_server_progress(list),
            Msg::SeriesSaved { id, req, r } => self.on_series_saved(bus, id, req, r),
            Msg::ProgressEdited { id, req, edit, r } => {
                self.on_progress_edited(bus, id, req, edit, r)
            }
            Msg::Cover { cover_id, ok } => self.on_cover(bus, cover_id, ok),
            // A stopped sync's messages still queued (else Stop looks like it did
            // nothing when one comes in after it): dropped.
            Msg::SyncProgress(_)
            | Msg::AccountSync { .. }
            | Msg::AccountSynced { .. }
            | Msg::Synced { .. }
                if !self.syncing => {}
            Msg::SyncProgress(s) => self.lib_stats = s,
            Msg::AccountSync {
                account,
                phase,
                done,
                total,
            } => self.on_account_sync(account, phase, done, total),
            Msg::AccountSynced {
                account,
                took_ms,
                r,
            } => self.on_account_synced(account, took_ms, r),
            Msg::SignInUrl {
                round,
                url,
                redirect,
            } => self.on_signin_url(round, url, redirect),
            Msg::SignedIn { round, r } => self.on_signed_in(round, r),
            Msg::Reconnect => self.reconnect(),
            Msg::KeyringUnlocked => {
                self.keyring_wait = false;
                self.reconnect();
            }
            Msg::Checked { round, check } => {
                if round == self.check_round {
                    self.check = Some(check);
                }
            }
            Msg::Synced { r } => self.on_synced(r),
            Msg::Creds(mut list) => {
                for a in &mut list {
                    a.audio_rate = self.cfg.audio_rate;
                }
                if self.creds != list {
                    self.send_player(ToPlayer::Accounts { list: list.clone() });
                    self.creds = list;
                }
            }
            Msg::LinkUp(t) => self.on_link_up(t),
            Msg::Player(m) => self.on_player_msg(bus, m),
            Msg::Suggested(t) => self.on_suggested(t),
            Msg::LinkDown => self.on_link_down(bus),
            Msg::Lyrics { track, r } => self.on_lyrics_done(bus, &track, r),
        }
    }
}

async fn sleep_until(t: Option<Instant>) {
    match t {
        Some(t) => spectra_rt::time::sleep(t.saturating_duration_since(Instant::now())).await,
        None => std::future::pending().await,
    }
}
