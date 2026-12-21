//! Test connection: is the
//! address reachable (TLS, DNS, refused, timeout), a login page or proxy in
//! front, the right kind of server (Subsonic `ping`, Audiobookshelf
//! `/status`), and the credentials, if any were given. Nothing is saved;
//! the answer is kinds and our own words, never server text.

use std::time::Instant;

use spectra_music_core::model::MusicAccountCheck;

use crate::http::{Basic, NetError, Request, Response, Transport};
use crate::subsonic::{Creds, Salt};

mod abs;
mod subsonic;

/// What to test.
pub struct Target {
    pub abs: bool,
    pub url: String,
    pub basic: Option<Basic>,
    /// Subsonic: user and password or an API key; Audiobookshelf: a token
    /// (`ApiKey`). `None`: only the server is checked.
    pub creds: Option<Creds>,
}

pub async fn run(t: &Transport, salt: &Salt, target: Target) -> MusicAccountCheck {
    let url = target.url.trim().trim_end_matches('/').to_string();
    let mut c = MusicAccountCheck {
        step: "done".into(),
        ..Default::default()
    };
    if spectra_music_core::config::check_url(&url).is_err() {
        c.problem = Some("bad_url".into());
        return c;
    }
    let target = Target { url, ..target };
    if target.abs {
        abs::run(t, &target, c).await
    } else {
        subsonic::run(t, salt, &target, c).await
    }
}

/// One request and its time; a failed one as a problem kind.
async fn timed(t: &Transport, req: Request, c: &mut MusicAccountCheck) -> Option<Response> {
    let t0 = Instant::now();
    let r = t(req).await;
    if c.latency_ms.is_none() {
        c.latency_ms = Some(t0.elapsed().as_millis() as u64);
    }
    match r {
        Ok(r) => Some(r),
        Err(e) => {
            c.problem = Some(
                match e {
                    NetError::Timeout => "timeout",
                    NetError::Network("TLS error") => "tls",
                    NetError::Network("DNS error") => "dns",
                    NetError::Network("connection error") => "connection",
                    NetError::Network(_) => "network",
                }
                .into(),
            );
            None
        }
    }
}

/// An HTML page (a login page in front, a web UI).
fn html(r: &Response) -> bool {
    r.content_type
        .as_deref()
        .is_some_and(|c| c.contains("html"))
        || r.body.trim_ascii_start().starts_with(b"<")
}

/// The host of an address (`https://host:port/…` -> `host:port`), lowercase.
pub(crate) fn host_of(url: &str) -> String {
    url.split_once("://")
        .map_or("", |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// A reply that is not the server's own: a login in front, a refusal
/// before it, or not there at all; `other`: the "not this kind of server"
/// kind. `None`: look at the body. A login page is one Spectra can answer
/// (HTTP Basic: a 401 with `WWW-Authenticate: Basic`) or a redirect to a
/// login on another host (a forward-auth portal); a redirect on the
/// server's own host (its web UI's login) is the wrong address, and a
/// refusal without Basic is `blocked`.
fn in_front(r: &Response, target: &Target, other: &'static str) -> Option<&'static str> {
    let login = if target.basic.is_some() {
        "proxy_auth"
    } else {
        "login_page"
    };
    match r.status {
        300..=399 => {
            let to = r.header("location").unwrap_or("").to_ascii_lowercase();
            let elsewhere = to.contains("://") && host_of(&to) != host_of(&target.url);
            let words = ["login", "auth", "sso", "signin"]
                .iter()
                .any(|w| to.contains(w));
            Some(if elsewhere && words { login } else { other })
        }
        401 if r
            .header("www-authenticate")
            .is_some_and(|w| w.trim_start().to_ascii_lowercase().starts_with("basic")) =>
        {
            Some(login)
        }
        401 | 403 if html(r) || r.body.is_empty() => Some("blocked"),
        404 => Some("not_found"),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
