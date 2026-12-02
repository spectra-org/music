//! The library store's sync: when to sync, running one, and what
//! follows a sync (covers fetched ahead, the cover cache pruned). The
//! sync itself: `run` (every account in turn), `music` and `spoken` (an
//! account by kind), `tracks` (album tracks: per album or in bulk).

use super::*;

mod music;
mod parallel;
mod run;
mod scope;
mod spoken;
mod tracks;

impl Worker {
    pub(super) fn refresh(&self) -> Duration {
        Duration::from_secs(self.cfg.refresh_min as u64 * 60)
    }

    /// At start: a stored copy synced a moment ago (a reload) waits for the
    /// next refresh; else a sync once connected.
    pub(super) fn plan_first_sync(&mut self) {
        let age = self
            .lib_stats
            .synced_at
            .map(|t| self.now().saturating_sub(t));
        let fresh = Duration::from_millis(SYNC_FRESH_MS).min(self.refresh());
        match age {
            Some(a) if Duration::from_millis(a) < fresh => {
                self.next_sync =
                    Some(Instant::now() + self.refresh().saturating_sub(Duration::from_millis(a)));
            }
            _ => self.sync_wanted = Some(false),
        }
    }

    /// Syncs now if the server is there, else once it is. `asked`: by
    /// the user (paused accounts too).
    pub(super) fn want_sync(&mut self, asked: bool) {
        if self.syncing {
            self.sync_wanted = Some(asked || self.sync_wanted == Some(true));
            return;
        }
        if self.source.is_some() {
            self.start_sync(asked);
        } else {
            self.sync_wanted = Some(asked || self.sync_wanted == Some(true));
            // Waiting for the server counts as syncing (offline once it fails).
            self.lib_status = "syncing";
            self.kick();
        }
    }

    pub(super) fn start_sync(&mut self, asked: bool) {
        let Some(src) = self.source.clone() else {
            self.sync_wanted = Some(asked);
            return;
        };
        if self.syncing {
            return;
        }
        let scope = self.sync_scope(asked);
        if scope.is_empty() {
            self.next_sync = Some(Instant::now() + self.refresh());
            self.lib_status = self.idle_status();
            return;
        }
        self.syncing = true;
        self.next_sync = None;
        self.lib_status = "syncing";
        self.mark_syncing(&scope);
        let (tx, lib, clock) = (self.tx.clone(), self.lib.clone(), self.deps.clock.clone());
        let names: Vec<String> = self.accounts.iter().map(|a| a.name.clone()).collect();
        let refetch = std::mem::take(&mut self.refetch);
        self.sync_task = Some(spectra_rt::spawn(async move {
            let r = run::sync(src, names, scope, lib, refetch, clock, tx.clone()).await;
            let _ = tx.send(Msg::Synced { r });
        }));
    }

    pub(super) fn on_synced(&mut self, r: Result<Stats, Fail>) {
        self.syncing = false;
        self.settle_account_syncs();
        self.next_sync = Some(Instant::now() + self.refresh());
        match r {
            Ok(stats) => {
                self.lib_stats = stats;
                self.lib_status = "ok";
                self.refresh_spoken();
                self.home_seed = self.now();
                self.prefetch();
                self.prune_covers();
            }
            Err(f) => {
                self.lib_status = if f.offline() { "offline" } else { "error" };
                if !matches!(f, Fail::Store) {
                    self.request_failed(&f);
                }
                if f.offline() {
                    // Again as soon as the server is back.
                    self.sync_wanted.get_or_insert(false);
                }
            }
        }
        if let Some(full) = self.sync_wanted.take() {
            self.want_sync(full);
        }
    }

    /// Covers of the home shelves and the first Albums page, fetched ahead.
    pub(super) fn prefetch(&mut self) {
        let mut sorts: Vec<AlbumSort> = self.cfg.home.iter().map(|s| shelf_sort(*s)).collect();
        sorts.retain(|s| *s != AlbumSort::Random);
        let ids = {
            let l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
            let mut ids = l.cover_ids(&sorts, SHELF_SIZE, 0);
            if self.cfg.home.contains(&Shelf::Random) {
                ids.extend(l.cover_ids(&[AlbumSort::Random], SHELF_SIZE, self.home_seed));
            }
            ids.extend(l.cover_ids(&[AlbumSort::Newest], PREFETCH_PAGE, 0));
            ids
        };
        for c in ids {
            if covers::cached(&self.covers_dir, &c).is_none() {
                self.want_cover(&c, None);
            }
        }
    }

    pub(super) fn prune_covers(&self) {
        let (d, max) = (
            self.covers_dir.clone(),
            self.cfg.cover_cache_mb as u64 * 1024 * 1024,
        );
        spectra_rt::spawn_blocking(move || {
            let n = covers::prune(&d, max);
            if n > 0 {
                eprintln!("music: cover cache over its limit: dropped {n} least recently used");
            }
        });
    }
}

/// Runs `f` on the store off the loop's thread.
pub(super) async fn with_lib<T: Send + 'static>(
    lib: &Arc<Mutex<Library>>,
    f: impl FnOnce(&mut Library) -> rusqlite::Result<T> + Send + 'static,
) -> Result<T, Fail> {
    let lib = lib.clone();
    let r = spectra_rt::spawn_blocking(move || {
        let mut l = lib.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut l)
    })
    .await;
    match r {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => {
            eprintln!("music: library store: {e}");
            Err(Fail::Store)
        }
        Err(_) => Err(Fail::Store),
    }
}
