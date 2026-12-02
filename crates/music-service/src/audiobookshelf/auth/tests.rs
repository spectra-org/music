//! Renewing a browser login's token: on a 401 once (the request sent
//! again), the new pair kept in the keyring; a pair from a later login
//! taken when the renewal is refused; a fixed token never renewed; mpv
//! gets the session's public addresses and no token.

use std::sync::{Arc, Mutex};

use spectra_secret::{FakeStore, SecretStore};

use super::*;
use crate::http::Response;
use crate::source::{Provider, Streams};
use crate::tests::fake_net::{Seen, fake_transport, json};

const BASE: &str = "https://abs.example.invalid";

/// ABS taking `valid` as the access token; `/auth/refresh` swaps `r1` for
/// `a2`/`r2`.
fn server(valid: &'static str) -> impl Fn(&Request) -> Response + Send + Sync {
    move |r| {
        let path = r.url.split('?').next().unwrap().trim_start_matches(BASE);
        let refresh = r
            .headers
            .iter()
            .find(|(n, _)| n == "x-refresh-token")
            .map(|(_, v)| v.as_str());
        match path {
            "/auth/refresh" if refresh == Some("r1") => {
                json(r#"{"user":{"token":"old","accessToken":"a2","refreshToken":"r2"}}"#)
            }
            _ if r.bearer.as_deref() == Some(valid) || path.starts_with("/public/") => {
                if path.ends_with("/play") {
                    json(
                        r#"{"id":"sess1","currentTime":0,"duration":100,"audioTracks":[
                        {"startOffset":50,"duration":50,"contentUrl":"/api/items/b1/file/2"},
                        {"startOffset":0,"duration":50,"contentUrl":"/api/items/b1/file/1"}]}"#,
                    )
                } else {
                    json(r#"{"libraries":[]}"#)
                }
            }
            _ => Response {
                status: 401,
                content_type: Some("text/plain".into()),
                body: b"Unauthorized".to_vec(),
                ..Default::default()
            },
        }
    }
}

fn keyring(items: &[(&str, &str)]) -> Arc<FakeStore> {
    let s = Arc::new(FakeStore::default());
    for (k, v) in items {
        s.items.lock().unwrap().insert(k.to_string(), v.to_string());
    }
    s
}

fn renewing(valid: &'static str, store: &Arc<FakeStore>) -> (Abs, Seen) {
    let (t, seen) = fake_transport(server(valid));
    let store: Arc<dyn SecretStore> = store.clone();
    let tokens = Tokens::renewing(
        "a1".into(),
        "r1".into(),
        Some(Keep {
            store,
            access_key: "music/b".into(),
            refresh_key: "music/b/refresh".into(),
        }),
    );
    (
        Abs::new(BASE, "unused".into(), None, t).with_tokens(tokens),
        seen,
    )
}

fn paths(seen: &Seen) -> Vec<String> {
    let s: &Mutex<Vec<Request>> = seen;
    s.lock()
        .unwrap()
        .iter()
        .map(|r| r.url.trim_start_matches(BASE).to_string())
        .collect()
}

#[spectra_rt::test]
async fn renewed_once_and_kept() {
    let store = keyring(&[("music/b", "a1"), ("music/b/refresh", "r1")]);
    let (abs, seen) = renewing("a2", &store);
    abs.ping().await.unwrap();
    assert_eq!(
        paths(&seen),
        ["/api/me", "/auth/refresh", "/api/me", "/api/libraries"]
    );
    let items = store.items.lock().unwrap().clone();
    assert_eq!(items["music/b"], "a2");
    assert_eq!(items["music/b/refresh"], "r2");
    abs.ping().await.unwrap();
    assert_eq!(paths(&seen).len(), 5, "no second renewal");
}

#[spectra_rt::test]
async fn refused_renewal_takes_a_later_login() {
    // Logged in again since: the keyring holds a3/r3.
    let store = keyring(&[("music/b", "a3"), ("music/b/refresh", "r3")]);
    let (t, _) = fake_transport(server("a3"));
    let s: Arc<dyn SecretStore> = store.clone();
    let tokens = Tokens::renewing(
        "a0".into(),
        "r0".into(),
        Some(Keep {
            store: s,
            access_key: "music/b".into(),
            refresh_key: "music/b/refresh".into(),
        }),
    );
    let abs = Abs::new(BASE, "x".into(), None, t).with_tokens(tokens.clone());
    abs.ping().await.unwrap();
    assert_eq!(tokens.access(), "a3");
    // Nothing newer: refused.
    let store = keyring(&[("music/b", "a1"), ("music/b/refresh", "r1x")]);
    let (abs, _) = renewing("never", &store);
    *abs.tokens.lock() = Pair {
        access: "a1".into(),
        refresh: Some("r1x".into()),
    };
    assert_eq!(abs.ping().await.err(), Some(SourceError::Auth));
}

#[spectra_rt::test]
async fn fixed_token_never_renewed() {
    let (t, seen) = fake_transport(server("other"));
    let abs = Abs::new(BASE, "a1".into(), None, t);
    assert_eq!(abs.ping().await.err(), Some(SourceError::Auth));
    assert_eq!(paths(&seen), ["/api/me"]);
}

#[spectra_rt::test]
async fn mpv_gets_public_session_addresses() {
    let store = keyring(&[]);
    let (abs, _) = renewing("a1", &store);
    assert!(abs.stream_headers().is_empty());
    let o = abs.open("b1").await.unwrap().unwrap();
    let (f1, f2) = (
        format!("{BASE}/public/session/sess1/track/1"),
        format!("{BASE}/public/session/sess1/track/2"),
    );
    assert_eq!(
        o.url,
        format!(
            "edl://%{}%{f1},length=50.000;%{}%{f2},length=50.000",
            f1.len(),
            f2.len()
        )
    );
    assert!(!o.url.contains("token"));
}

#[test]
fn shared_equal_by_kind() {
    let a = Shared(Some(Tokens::renewing("a".into(), "r".into(), None)));
    let b = Shared(Some(Tokens::renewing("b".into(), "s".into(), None)));
    assert_eq!(a, b);
    assert_ne!(a, Shared::default());
    assert!(!format!("{a:?}{:?}", a.0).contains("\"a\""));
}
