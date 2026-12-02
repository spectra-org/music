//! The connection to the servers (every account): connecting, failures
//! and retry backoff, and why a request can't go to a server now.

use super::*;

/// One account tried: its provider (scoped) and secrets, or why not.
struct Tried {
    info: MusicAccountInfo,
    member: Option<Arc<Scoped>>,
    wire: Option<WireAccount>,
    server: Option<ServerInfo>,
    fail: Option<Fail>,
}

/// Logs in and pings one account.
async fn try_account(
    a: Account,
    fixed: Option<Fixed>,
    secrets: Arc<dyn SecretStore>,
    transport: crate::http::Transport,
    salt: crate::subsonic::Salt,
) -> Tried {
    let built: Result<(Arc<dyn Provider>, WireAccount), Fail> =
        match fixed.and_then(|f| f.get(&a.name)) {
            // Tests: the player gets the same fixed provider.
            Some(p) => Ok((
                p,
                WireAccount {
                    name: a.name.clone(),
                    url: a.url.clone(),
                    ..Default::default()
                },
            )),
            None => match login(&a, &secrets).await {
                Ok((creds, proxy)) => {
                    let mut wire = WireAccount::new(
                        &a.name,
                        &a.url,
                        &creds,
                        proxy.as_ref(),
                        a.max_bit_rate,
                        a.format.clone(),
                    );
                    wire.kind = a.kind.as_str().into();
                    // A browser login's token: one for both sides.
                    wire.tokens = abs_tokens(&a, &creds, &secrets).await;
                    let tokens = wire.tokens.clone();
                    Ok((provider(&a, creds, proxy, transport, salt, tokens), wire))
                }
                Err(e) => Err(Fail::Password(e)),
            },
        };
    let mut info = MusicAccountInfo {
        name: a.name.clone(),
        kind: a.kind.as_str().into(),
        status: "connecting".into(),
        ..Default::default()
    };
    let (p, wire) = match built {
        Ok(b) => b,
        Err(f) => {
            // A locked keyring: quiet, connects once it unlocks.
            if matches!(&f, Fail::Password(p) if p.locked()) {
                info.status = "keyring".into();
            } else {
                info.status = "error".into();
                info.error = Some(f.kind().into());
            }
            return Tried {
                info,
                member: None,
                wire: None,
                server: None,
                fail: Some(f),
            };
        }
    };
    let member = Arc::new(Scoped::new(&a.name, p.clone()));
    let pinged = member.ping().await;
    // After the ping: Audiobookshelf knows its libraries then.
    let caps = p.capabilities();
    info.media = caps.kind_names();
    info.features = caps.feature_names();
    info.libraries = p.libraries();
    match pinged {
        Ok(s) => {
            info.status = "ok".into();
            Tried {
                info,
                member: Some(member),
                wire: Some(wire),
                server: Some(s),
                fail: None,
            }
        }
        Err(e) => {
            let f = Fail::Source(e);
            info.status = if f.offline() { "offline" } else { "error" }.into();
            info.error = Some(f.kind().into());
            // Offline: kept (requests try it again); refused: left out.
            let keep = f.offline();
            Tried {
                info,
                member: keep.then_some(member),
                wire: Some(wire),
                server: None,
                fail: Some(f),
            }
        }
    }
}

impl Worker {
    pub(super) fn connect(&mut self) {
        if self.accounts.is_empty() || self.connecting {
            return;
        }
        self.connecting = true;
        self.retry_at = None;
        if self.status != "ok" {
            self.status = "connecting";
        }
        let tx = self.tx.clone();
        let accounts = self.accounts.clone();
        let fixed = self.deps.source.clone();
        let secrets = self.deps.secrets.clone();
        let transport = self.deps.transport.clone();
        let salt = self.deps.salt.clone();
        spectra_rt::spawn(async move {
            let mut tried = Vec::new();
            for a in accounts {
                tried.push(
                    try_account(
                        a,
                        fixed.clone(),
                        secrets.clone(),
                        transport.clone(),
                        salt.clone(),
                    )
                    .await,
                );
            }
            let wires: Vec<WireAccount> = tried.iter().filter_map(|t| t.wire.clone()).collect();
            if !wires.is_empty() {
                let _ = tx.send(Msg::Creds(wires));
            }
            let accounts: Vec<MusicAccountInfo> = tried.iter().map(|t| t.info.clone()).collect();
            let server = tried.iter().find_map(|t| t.server.clone());
            let first_fail = tried.iter().find_map(|t| t.fail.clone());
            let members: Vec<Arc<Scoped>> = tried.into_iter().filter_map(|t| t.member).collect();
            // Up while any account answers; else the first account's failure.
            let r = match (server, first_fail) {
                (Some(s), _) => Ok((Arc::new(Fleet::new(members)), s)),
                (None, Some(f)) => Err(f),
                (None, None) => Err(Fail::Unavailable("no_account")),
            };
            let _ = tx.send(Msg::Connected { r, accounts });
        });
    }

    pub(super) fn on_connected(
        &mut self,
        r: Result<(Arc<Fleet>, ServerInfo), Fail>,
        accounts: Vec<MusicAccountInfo>,
    ) {
        self.connecting = false;
        self.account_info = accounts;
        match r {
            Ok((s, info)) => {
                // The server line names the first account that answered.
                let name = self
                    .account_info
                    .iter()
                    .find(|a| a.status == "ok")
                    .map(|a| a.name.clone())
                    .unwrap_or_default();
                self.source = Some(s);
                self.status = "ok";
                self.error = None;
                self.failures = 0;
                self.server = Some(MusicServerInfo {
                    name,
                    version: info.version,
                    open_subsonic: info.open_subsonic,
                });
                if let Some(full) = self.sync_wanted.take() {
                    self.start_sync(full);
                }
                self.plan_progress();
            }
            Err(f) => self.failed(&f),
        }
        self.wait_for_keyring();
        // A sign-in finished while this attempt ran: again, with it.
        if std::mem::take(&mut self.reconnect_after) {
            self.reconnect();
        }
    }
    /// An account waits for a locked keyring: one watcher, which
    /// reconnects once the lock screen's PAM run unlocked it. No prompt.
    fn wait_for_keyring(&mut self) {
        let locked = self.account_info.iter().any(|a| a.status == "keyring");
        if !locked || self.keyring_wait {
            return;
        }
        self.keyring_wait = true;
        eprintln!("music: waiting for the keyring to unlock");
        let (secrets, tx) = (self.deps.secrets.clone(), self.tx.clone());
        spectra_rt::spawn(async move {
            secrets.wait_unlocked().await;
            let _ = tx.send(Msg::KeyringUnlocked);
        });
    }

    /// A failure from connecting or a request: offline retries with backoff,
    /// a refusal waits for the next request.
    pub(super) fn failed(&mut self, f: &Fail) {
        if matches!(f, Fail::Password(p) if p.locked()) {
            // A locked keyring: no error, no prompt; `wait_for_keyring` reconnects.
            self.status = "connecting";
            self.error = None;
            self.source = None;
            self.refused_at = Some(Instant::now());
            return;
        }
        self.error = Some(f.kind());
        if self.sync_wanted.is_some() && !self.syncing {
            // The sync waiting for the server can't run.
            self.lib_status = if f.offline() { "offline" } else { "error" };
        }
        if f.offline() {
            self.status = "offline";
            let secs = (RETRY_FIRST_S << self.failures.min(4)).min(RETRY_MAX_S);
            self.failures += 1;
            self.retry_at = Some(Instant::now() + Duration::from_secs(secs));
        } else {
            self.status = "error";
            self.source = None;
            self.refused_at = Some(Instant::now());
            eprintln!("music: {}", f.kind());
        }
    }

    /// A request failed: only an unreachable server or a refusal changes
    /// the account's state (not_found etc. are the request's own).
    pub(super) fn request_failed(&mut self, f: &Fail) {
        let refused = matches!(
            f,
            Fail::Source(SourceError::Auth | SourceError::ProxyAuth) | Fail::Password(_)
        );
        if f.offline() || refused {
            self.failed(f);
        }
    }

    /// Before a request: no source yet and not refused a moment ago: try.
    pub(super) fn kick(&mut self) {
        if self.source.is_some() || self.connecting || self.accounts.is_empty() {
            return;
        }
        if self.refused_at.is_some_and(|t| t.elapsed() < REFUSED_RETRY) {
            return;
        }
        self.connect();
    }

    /// Why a request can't go to the server now.
    pub(super) fn unavailable(&self) -> &'static str {
        if !self.cfg.enable {
            "disabled"
        } else if self.accounts.is_empty() {
            "no_account"
        } else {
            self.error.unwrap_or("offline")
        }
    }
}
