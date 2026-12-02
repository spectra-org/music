//! The Audiobookshelf adapter: podcasts and audiobooks over
//! ABS's REST API (2.x). Logged in with an API token or the browser
//! login's token (renewed, `auth`; `Authorization: Bearer`); with a
//! proxy in front (`proxy_auth = "basic"`, Authelia) Basic takes the
//! Authorization header and the token goes as `?token=` (ABS reads both). Playback opens an ABS session (`/api/items/:id/play`),
//! which hands out the audio files; progress is synced through it, or
//! straight to `/api/me/progress` without one.
//!
//! Privacy: titles, authors and descriptions never go to the log.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use spectra_music_core::model::{MediaKind, MusicLibraryRef};
use spectra_rt::BoxFuture;

use crate::http::{Basic, Method, NetError, Request, Response, Transport};
use crate::source::{
    Audiobooks, Capabilities, Covers, Feature, Identity, Podcasts, Progress, Provider,
    ProviderKind, Res, ServerInfo, SourceError, Streams,
};
use crate::subsonic::encode;

pub mod auth;
mod books;
mod groups;
mod libraries;
pub mod map;
mod places;
mod podcasts;
mod progress;
pub(crate) mod raw;
mod streams;

/// What every ABS server offers.
pub const FEATURES: [Feature; 2] = [Feature::ProgressSync, Feature::Cover];

/// Items per request when walking a library.
const PAGE: u32 = 100;

/// An open playback session, by item id.
#[derive(Clone, Debug, Default)]
struct Session {
    id: String,
    /// The last report: position (seconds) and when (unix ms).
    last: (f64, u64),
}

pub struct Abs {
    base: String,
    tokens: Arc<auth::Tokens>,
    proxy: Option<Basic>,
    transport: Transport,
    identity: Identity,
    /// The libraries, asked once (book and podcast ones, hidden ones too).
    libraries: Mutex<Option<Vec<raw::Library>>>,
    /// The config's `hide_libraries` and `separate_libraries` (names or ids);
    /// changed live by the accounts manager.
    rules: Mutex<(Vec<String>, Vec<String>)>,
    sessions: Mutex<HashMap<String, Session>>,
}

impl Abs {
    pub fn new(url: &str, token: String, proxy: Option<Basic>, transport: Transport) -> Self {
        Self {
            base: url.trim_end_matches('/').to_string(),
            tokens: auth::Tokens::fixed(token),
            proxy,
            transport,
            identity: Identity {
                account: String::new(),
                kind: ProviderKind::Audiobookshelf,
            },
            libraries: Mutex::new(None),
            rules: Mutex::new((Vec::new(), Vec::new())),
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Its token from `tokens` (renewed there, shared with the other side
    /// of the service).
    pub fn with_tokens(mut self, tokens: Arc<auth::Tokens>) -> Self {
        self.tokens = tokens;
        self
    }

    /// The account it is.
    pub fn named(mut self, account: &str) -> Self {
        self.identity.account = account.to_string();
        self
    }

    /// `<base><path>?<query>`, with `token=` when a proxy takes the
    /// Authorization header. `path` starts with `/`.
    fn url(&self, path: &str, query: &[(&str, String)]) -> String {
        self.url_with(path, query, &self.tokens.access())
    }

    fn url_with(&self, path: &str, query: &[(&str, String)], token: &str) -> String {
        let mut q: Vec<String> = query
            .iter()
            .map(|(k, v)| format!("{k}={}", encode(v)))
            .collect();
        if self.proxy.is_some() {
            q.push(format!("token={}", encode(token)));
        }
        let sep = if path.contains('?') { '&' } else { '?' };
        if q.is_empty() {
            format!("{}{path}", self.base)
        } else {
            format!("{}{path}{sep}{}", self.base, q.join("&"))
        }
    }

    /// A request; after a 401 a browser login's token is renewed and the
    /// request sent once more.
    async fn send(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<serde_json::Value>,
    ) -> Res<Response> {
        let used = self.tokens.access();
        let body = body.map(|b| b.to_string().into_bytes());
        match self
            .send_with(method, path, query, body.clone(), &used)
            .await
        {
            Err(SourceError::Auth) if self.tokens.renews() => {
                self.renew(&used).await?;
                let token = self.tokens.access();
                self.send_with(method, path, query, body, &token).await
            }
            r => r,
        }
    }

    async fn send_with(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<Vec<u8>>,
        token: &str,
    ) -> Res<Response> {
        let req = Request {
            method,
            bearer: self.proxy.is_none().then(|| token.to_string()),
            body,
            ..Request::get(self.url_with(path, query, token), self.proxy.clone())
        };
        let r = (self.transport)(req).await.map_err(|e| match e {
            NetError::Timeout => SourceError::Timeout,
            NetError::Network(_) => SourceError::Network,
        })?;
        self.check(&r)?;
        Ok(r)
    }

    /// A status to a result: a redirect, or a 401/403 in HTML with a proxy
    /// configured, is the proxy's refusal.
    fn check(&self, r: &Response) -> Res<()> {
        let html = r
            .content_type
            .as_deref()
            .is_some_and(|c| c.contains("html"));
        match r.status {
            200..=299 => Ok(()),
            300..=399 => Err(SourceError::ProxyAuth),
            401 | 403 if self.proxy.is_some() && html => Err(SourceError::ProxyAuth),
            401 | 403 => Err(SourceError::Auth),
            404 => Err(SourceError::NotFound),
            _ => Err(SourceError::Server),
        }
    }

    async fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Res<T> {
        let r = self.send(Method::Get, path, query, None).await?;
        serde_json::from_slice(&r.body).map_err(|_| SourceError::BadReply)
    }

    /// One page of a library's items, newest added first.
    async fn page(&self, library: &str, limit: u32, page: u32) -> Res<raw::Page> {
        self.get(
            &format!("/api/libraries/{}/items", encode(library)),
            &[
                ("limit", limit.to_string()),
                ("page", page.to_string()),
                ("sort", "addedAt".into()),
                ("desc", "1".into()),
                ("minified", "1".into()),
            ],
        )
        .await
    }

    /// An item with its details (chapters, episodes).
    async fn item(&self, id: &str) -> Res<raw::Item> {
        self.get(
            &format!("/api/items/{}", encode(id)),
            &[("expanded", "1".into())],
        )
        .await
    }
}

impl Provider for Abs {
    fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Podcasts and audiobooks; once the libraries are known, only the
    /// kinds it has.
    fn capabilities(&self) -> Capabilities {
        let kinds = match self.visible() {
            None => vec![MediaKind::Podcast, MediaKind::Audiobook],
            Some(l) => {
                let mut k = Vec::new();
                if l.iter().any(|x| x.media_type == "podcast") {
                    k.push(MediaKind::Podcast);
                }
                if l.iter().any(|x| x.media_type == "book") {
                    k.push(MediaKind::Audiobook);
                }
                k
            }
        };
        Capabilities::new(&kinds, &FEATURES)
    }

    fn ping(&self) -> BoxFuture<'_, Res<ServerInfo>> {
        Box::pin(async move {
            let _: serde_json::Value = self.get("/api/me", &[]).await?;
            // The libraries now, so the capabilities say what it has.
            let _ = self.libraries_of("book").await;
            Ok(ServerInfo {
                version: None,
                open_subsonic: false,
            })
        })
    }

    fn libraries(&self) -> Vec<MusicLibraryRef> {
        self.library_refs()
    }
    fn set_libraries(&self, hide: Vec<String>, separate: Vec<String>) {
        self.set_rules(hide, separate);
    }
    fn podcasts(&self) -> Option<&dyn Podcasts> {
        Some(self)
    }
    fn audiobooks(&self) -> Option<&dyn Audiobooks> {
        Some(self)
    }
    fn progress(&self) -> Option<&dyn Progress> {
        Some(self)
    }
    fn covers(&self) -> Option<&dyn Covers> {
        Some(self)
    }
    fn streams(&self) -> Option<&dyn Streams> {
        Some(self)
    }
}

#[cfg(test)]
pub(crate) mod tests;
