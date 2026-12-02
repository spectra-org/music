//! Which accounts a sync covers, and each account's sync: one asked
//! for, every account (a full sync), or those whose automatic sync is not
//! paused; stopping a sync; per-account phase and progress.

use super::*;

impl Worker {
    /// The accounts the sync starting now covers.
    pub(in crate::run) fn sync_scope(&mut self, full: bool) -> Vec<String> {
        let wanted: Vec<String> = match self.sync_only.take() {
            Some(only) => only,
            None => self
                .accounts
                .iter()
                .filter(|a| full || self.auto_sync_of(&a.name))
                .map(|a| a.name.clone())
                .collect(),
        };
        wanted
            .into_iter()
            .filter(|n| self.accounts.iter().any(|a| &a.name == n))
            .collect()
    }

    fn auto_sync_of(&self, name: &str) -> bool {
        self.catalog
            .iter()
            .find(|e| e.account.name == name)
            .is_none_or(|e| e.auto_sync)
    }

    pub(in crate::run) fn idle_status(&self) -> &'static str {
        if self.lib_stats.synced_at.is_some() {
            "ok"
        } else {
            "never"
        }
    }

    pub(in crate::run) fn mark_syncing(&mut self, scope: &[String]) {
        for n in scope {
            let s = self.acc_sync.entry(n.clone()).or_default();
            s.status = "syncing".into();
            s.phase.clear();
            (s.done, s.total, s.error) = (0, 0, None);
        }
    }

    /// `sync` with an `account`: that account now (or once its
    /// server is there).
    pub(in crate::run) fn sync_account(&mut self, name: &str) -> Result<(), &'static str> {
        if !self.accounts.iter().any(|a| a.name == name) {
            return Err(if self.catalog.iter().any(|e| e.account.name == name) {
                "off"
            } else {
                "not_found"
            });
        }
        match &mut self.sync_only {
            Some(list) if !list.iter().any(|n| n == name) => list.push(name.into()),
            Some(_) => {}
            // A wanted sync of everything covers it.
            None if self.sync_wanted.is_some() => {}
            None => self.sync_only = Some(vec![name.into()]),
        }
        let s = self.acc_sync.entry(name.into()).or_default();
        if s.status != "syncing" {
            s.status = "waiting".into();
        }
        self.want_sync(true);
        Ok(())
    }

    /// A sync of everything (the `sync` action without an account).
    pub(in crate::run) fn sync_all(&mut self) {
        self.sync_only = None;
        for a in &self.accounts {
            let s = self.acc_sync.entry(a.name.clone()).or_default();
            if s.status != "syncing" {
                s.status = "waiting".into();
            }
        }
        self.want_sync(true);
    }

    /// `sync_stop`: the running sync ends; what it stored stays.
    pub(in crate::run) fn stop_sync(&mut self) -> Result<(), &'static str> {
        self.sync_wanted = None;
        self.sync_only = None;
        self.refetch = false;
        if let Some(t) = self.sync_task.take() {
            t.abort();
        }
        for s in self.acc_sync.values_mut() {
            if s.status == "syncing" || s.status == "waiting" {
                s.status = "idle".into();
                s.phase.clear();
                (s.done, s.total) = (0, 0);
            }
        }
        if self.syncing {
            self.syncing = false;
            self.next_sync = Some(Instant::now() + self.refresh());
        }
        self.lib_stats = self.lib.lock().unwrap_or_else(|e| e.into_inner()).stats();
        self.lib_status = self.idle_status();
        self.refresh_counts();
        Ok(())
    }

    /// One account's sync moved on.
    pub(in crate::run) fn on_account_sync(
        &mut self,
        account: String,
        phase: &'static str,
        done: u32,
        total: u32,
    ) {
        let s = self.acc_sync.entry(account).or_default();
        s.status = "syncing".into();
        s.phase = phase.into();
        (s.done, s.total) = (done, total);
    }

    /// One account's sync ended.
    pub(in crate::run) fn on_account_synced(
        &mut self,
        account: String,
        took_ms: u64,
        r: Result<(), &'static str>,
    ) {
        let s = self.acc_sync.entry(account).or_default();
        s.phase.clear();
        (s.done, s.total) = (0, 0);
        match r {
            Ok(()) => {
                s.status = "idle".into();
                s.took_ms = Some(took_ms);
                s.error = None;
            }
            Err(k) => {
                s.status = if matches!(k, "timeout" | "network") {
                    "offline"
                } else {
                    "error"
                }
                .into();
                s.error = Some(k.into());
            }
        }
        self.refresh_counts();
    }

    /// The whole sync ended: nothing is left syncing or waiting.
    pub(in crate::run) fn settle_account_syncs(&mut self) {
        for s in self.acc_sync.values_mut() {
            if s.status == "syncing" || (s.status == "waiting" && self.sync_wanted.is_none()) {
                s.status = "idle".into();
                s.phase.clear();
            }
        }
        self.sync_task = None;
        self.refresh_counts();
    }
}
