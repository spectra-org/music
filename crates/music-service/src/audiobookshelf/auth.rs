//! The adapter's token. An API token, or the token older ABS hands
//! out at login, stays as it is. The browser login's access token lasts an
//! hour (ABS 2.26+): on a 401 it is renewed with the refresh token
//! (`POST /auth/refresh`, `x-refresh-token`), which lasts 30 days from its
//! last use and rotates each time (ABS still takes the previous one for 10
//! minutes and answers the current pair, so two renewals at once agree).
//! The new pair goes back to the keyring. The library side and the player
//! of one service share one `Tokens` per account (`Shared`, handed over
//! in-process with the account), so a rotation reaches both.

use std::fmt;
use std::sync::{Arc, Mutex};

use spectra_secret::SecretStore;

use super::{Abs, raw};
use crate::http::{Method, NetError, Request};
use crate::source::{Res, SourceError};

/// Where renewed tokens are kept (the keyring).
pub struct Keep {
    pub store: Arc<dyn SecretStore>,
    pub access_key: String,
    pub refresh_key: String,
}

struct Pair {
    access: String,
    refresh: Option<String>,
}

pub struct Tokens {
    pair: Mutex<Pair>,
    keep: Option<Keep>,
}

impl fmt::Debug for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tokens(<hidden>, renews: {})", self.renews())
    }
}

impl Tokens {
    /// A token that is never renewed.
    pub fn fixed(access: String) -> Arc<Self> {
        Arc::new(Self {
            pair: Mutex::new(Pair {
                access,
                refresh: None,
            }),
            keep: None,
        })
    }

    /// The browser login's pair, renewed when needed and kept in `keep`.
    pub fn renewing(access: String, refresh: String, keep: Option<Keep>) -> Arc<Self> {
        Arc::new(Self {
            pair: Mutex::new(Pair {
                access,
                refresh: Some(refresh),
            }),
            keep,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Pair> {
        self.pair.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn access(&self) -> String {
        self.lock().access.clone()
    }

    fn refresh(&self) -> Option<String> {
        self.lock().refresh.clone()
    }

    pub fn renews(&self) -> bool {
        self.lock().refresh.is_some()
    }

    fn set(&self, access: String, refresh: String) {
        *self.lock() = Pair {
            access,
            refresh: Some(refresh),
        };
    }

    /// The pair in the keyring (a later login may have put a new one).
    async fn kept(&self) -> Option<(String, String)> {
        let k = self.keep.as_ref()?;
        let a = k.store.get(&k.access_key).await.ok()??;
        let r = k.store.get(&k.refresh_key).await.ok()??;
        Some((a, r))
    }

    async fn save(&self, access: &str, refresh: &str) {
        let Some(k) = &self.keep else { return };
        let a = k.store.set(&k.access_key, access).await;
        let r = k.store.set(&k.refresh_key, refresh).await;
        if a.is_err() || r.is_err() {
            eprintln!(
                "audiobookshelf: the renewed token could not be kept in the keyring; it lasts until the service stops"
            );
        }
    }
}

/// One account's `Tokens`, shared in the service. Two renewing ones
/// count as equal: a reconnect (new `Tokens`, same keyring pair) does not
/// rebuild the player's providers (their open sessions); should the two
/// drift apart, a failed renewal takes the pair the other kept.
#[derive(Clone, Default)]
pub struct Shared(pub Option<Arc<Tokens>>);

impl PartialEq for Shared {
    fn eq(&self, o: &Self) -> bool {
        self.0.is_some() == o.0.is_some()
    }
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Shared({})", self.0.is_some())
    }
}

impl Abs {
    /// After a 401 with `used`: a new access token (unless another request
    /// got one meanwhile), else `Auth`.
    pub(super) async fn renew(&self, used: &str) -> Res<()> {
        if self.tokens.access() != used {
            return Ok(());
        }
        let Some(refresh) = self.tokens.refresh() else {
            return Err(SourceError::Auth);
        };
        match self.refreshed(&refresh).await {
            Ok((a, r)) => {
                self.tokens.set(a.clone(), r.clone());
                self.tokens.save(&a, &r).await;
                Ok(())
            }
            // Logged in again since (`spectra-music login`): that pair.
            Err(SourceError::Auth) => match self.tokens.kept().await {
                Some((a, r)) if r != refresh => {
                    self.tokens.set(a, r);
                    Ok(())
                }
                _ => Err(SourceError::Auth),
            },
            Err(e) => Err(e),
        }
    }

    /// `POST /auth/refresh`: the new access and refresh token.
    async fn refreshed(&self, refresh: &str) -> Res<(String, String)> {
        let req = Request {
            method: Method::Post,
            headers: vec![("x-refresh-token".into(), refresh.into())],
            ..Request::get(format!("{}/auth/refresh", self.base), self.proxy.clone())
        };
        let r = (self.transport)(req).await.map_err(|e| match e {
            NetError::Timeout => SourceError::Timeout,
            NetError::Network(_) => SourceError::Network,
        })?;
        self.check(&r)?;
        let reply: raw::LoginReply =
            serde_json::from_slice(&r.body).map_err(|_| SourceError::BadReply)?;
        match reply.user.tokens() {
            Some((a, Some(r))) => Ok((a, r)),
            Some((a, None)) => Ok((a, refresh.to_string())),
            None => Err(SourceError::BadReply),
        }
    }
}

#[cfg(test)]
mod tests;
