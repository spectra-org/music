//! `state.music.accounts` as the accounts manager shows them: every
//! account (also those turned off), merged with what the connection knows,
//! the store's counts and each one's sync.

use spectra_music_core::config::overlay::{Entry, Origin, config_lines};
use spectra_music_core::config::{Account, Kind, ProxyAuth};
use spectra_music_core::model::{MusicAccountInfo, MusicAccountSync, MusicSignIn};

use super::super::Worker;

/// The host of an address (no scheme, user, port or path).
pub(in crate::run) fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("");
    match host.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !h.ends_with(']') => h.into(),
        _ => host.into(),
    }
}

/// How an account signs in (never the secret).
fn auth_of(a: &Account) -> &'static str {
    if a.uses_api_key() {
        "api_key"
    } else if a.password_file.is_some() || a.password_command.is_some() {
        "password_file"
    } else if a.kind == Kind::Audiobookshelf {
        "keyring_token"
    } else {
        "password"
    }
}

/// Whether it can sign in: no secret anywhere is "Sign in needed"
/// (a music.toml account on a fresh install), a refused one "expired".
fn login_of(i: &MusicAccountInfo) -> &'static str {
    match (i.status.as_str(), i.error.as_deref()) {
        ("error", Some("no_password")) => "needed",
        ("error", Some("auth" | "proxy_auth")) => "expired",
        _ => "ok",
    }
}

impl Worker {
    fn account_of(&self, e: &Entry) -> MusicAccountInfo {
        let a = &e.account;
        let mut i = self
            .account_info
            .iter()
            .find(|i| i.name == a.name)
            .cloned()
            .unwrap_or_else(|| MusicAccountInfo {
                name: a.name.clone(),
                kind: a.kind.as_str().into(),
                status: "connecting".into(),
                ..Default::default()
            });
        if !e.enabled || !self.cfg.enable {
            i.status = "off".into();
            i.error = None;
        }
        i.url = a.url.clone();
        i.host = host_of(&a.url);
        i.source = e.origin.as_str().into();
        i.enabled = e.enabled;
        i.auto_sync = e.auto_sync;
        i.auth = auth_of(a).into();
        i.proxy = a.proxy_auth == ProxyAuth::Basic;
        i.changed = e.changed.clone();
        i.config = config_lines(e);
        i.locked = e.locked.clone();
        i.managed_by = match e.origin {
            Origin::Config => "music.toml".into(),
            Origin::App => String::new(),
        };
        i.adopted = e.adopted;
        i.login = login_of(&i).into();
        for l in &mut i.libraries {
            l.changed = e.changed.contains(&format!("library:{}", l.id));
        }
        i.counts = self.acc_counts.get(&a.name).cloned().unwrap_or_default();
        i.sync = self
            .acc_sync
            .get(&a.name)
            .cloned()
            .unwrap_or_else(|| MusicAccountSync {
                status: "idle".into(),
                ..Default::default()
            });
        i
    }

    /// `state.music.accounts`: every account in order (the
    /// config's, then those added in the app), on or off.
    pub(in crate::run) fn accounts_info(&self) -> Vec<MusicAccountInfo> {
        self.catalog.iter().map(|e| self.account_of(e)).collect()
    }

    /// `state.music.signin`.
    pub(in crate::run) fn signin_info(&self) -> Option<MusicSignIn> {
        self.signin.as_ref().map(|s| s.info.clone())
    }

    /// The store's counts and sync times per account, read again.
    pub(in crate::run) fn refresh_counts(&mut self) {
        let l = self.lib.lock().unwrap_or_else(|e| e.into_inner());
        for e in &self.catalog {
            let n = &e.account.name;
            self.acc_counts.insert(n.clone(), l.account_counts(n));
            let s = self
                .acc_sync
                .entry(n.clone())
                .or_insert_with(|| MusicAccountSync {
                    status: "idle".into(),
                    ..Default::default()
                });
            s.synced_at = l.account_synced(n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        assert_eq!(
            host_of("https://music.example.net/rest"),
            "music.example.net"
        );
        assert_eq!(host_of("http://127.0.0.1:4533"), "127.0.0.1");
        assert_eq!(
            host_of("https://u@abs.example.net:8443/x"),
            "abs.example.net"
        );
        assert_eq!(host_of("http://[::1]"), "[::1]");
    }
}
