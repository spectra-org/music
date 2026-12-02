//! The Subsonic/OpenSubsonic adapter: JSON API 1.16.1, token auth
//! (`t = md5(password + salt)`, a fresh salt per request) or an OpenSubsonic
//! `apiKey`, and optionally HTTP Basic for a proxy in front (Authelia).
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::http::{Basic, NetError, Request, Response, Transport};
use crate::lyrics;
use crate::source::{Identity, ProviderKind, Res, SourceError};

mod auth;
mod lists;
mod parts;
mod raw;
mod reply;
mod similar;
mod source;

pub use auth::{Salt, encode, random_salt, token};
pub use reply::check;
pub use source::FEATURES;

pub const API_VERSION: &str = "1.16.1";
pub const CLIENT: &str = "spectra";

/// How the server itself is logged in to.
#[derive(Clone, PartialEq, Eq)]
pub enum Creds {
    Token { user: String, password: String },
    ApiKey(String),
}

impl std::fmt::Debug for Creds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Token { user, .. } => write!(f, "Token({user:?}, <hidden>)"),
            Self::ApiKey(_) => f.write_str("ApiKey(<hidden>)"),
        }
    }
}

pub struct Subsonic {
    base: String,
    creds: Creds,
    proxy: Option<Basic>,
    transport: Transport,
    salt: Salt,
    pub max_bit_rate: Option<u32>,
    pub format: Option<String>,
    /// The server lists the OpenSubsonic `songLyrics` extension; asked once.
    song_lyrics: Mutex<Option<bool>>,
    /// Which account it is (`named`).
    identity: Identity,
}

impl Subsonic {
    pub fn new(
        url: &str,
        creds: Creds,
        proxy: Option<Basic>,
        transport: Transport,
        salt: Salt,
    ) -> Self {
        Self {
            base: url.trim_end_matches('/').to_string(),
            creds,
            proxy,
            transport,
            salt,
            max_bit_rate: None,
            format: None,
            song_lyrics: Mutex::new(None),
            identity: Identity {
                account: String::new(),
                kind: ProviderKind::Subsonic,
            },
        }
    }

    /// The account it is.
    pub fn named(mut self, account: &str) -> Self {
        self.identity.account = account.to_string();
        self
    }

    /// `<base>/rest/<method>?<auth>&v&c&f=json&<params>`.
    pub fn url(&self, method: &str, params: &[(&str, String)]) -> String {
        let mut q = match &self.creds {
            Creds::Token { user, password } => {
                let s = (self.salt)();
                format!(
                    "u={}&t={}&s={}",
                    encode(user),
                    token(password, &s),
                    encode(&s)
                )
            }
            Creds::ApiKey(k) => format!("apiKey={}", encode(k)),
        };
        q.push_str(&format!("&v={API_VERSION}&c={CLIENT}&f=json"));
        for (k, v) in params {
            q.push_str(&format!("&{k}={}", encode(v)));
        }
        format!("{}/rest/{method}?{q}", self.base)
    }

    async fn get(&self, method: &str, params: &[(&str, String)]) -> Res<Response> {
        let req = Request::get(self.url(method, params), self.proxy.clone());
        (self.transport)(req).await.map_err(|e| match e {
            NetError::Timeout => SourceError::Timeout,
            NetError::Network(_) => SourceError::Network,
        })
    }

    /// The `subsonic-response` object of a successful call.
    async fn call(&self, method: &str, params: &[(&str, String)]) -> Res<Value> {
        check(&self.get(method, params).await?)
    }

    /// Whether `getLyricsBySongId` exists. Any answer is remembered;
    /// an unreachable server is asked again next time.
    async fn song_lyrics(&self) -> Res<bool> {
        if let Some(b) = *self.song_lyrics.lock().unwrap_or_else(|e| e.into_inner()) {
            return Ok(b);
        }
        let has = match self.call("getOpenSubsonicExtensions", &[]).await {
            Ok(v) => lyrics::server::has_song_lyrics(&v),
            Err(e) if e.offline() => return Err(e),
            Err(_) => false,
        };
        *self.song_lyrics.lock().unwrap_or_else(|e| e.into_inner()) = Some(has);
        Ok(has)
    }

    async fn part<T: DeserializeOwned>(
        &self,
        method: &str,
        params: &[(&str, String)],
        key: &str,
    ) -> Res<T> {
        let v = self.call(method, params).await?;
        let part = v.get(key).cloned().unwrap_or(Value::Null);
        serde_json::from_value(part).map_err(|_| SourceError::BadReply)
    }
}

#[cfg(test)]
mod tests;
