//! A Subsonic reply to a result: its status and error codes, and what a
//! proxy in front answers instead.

use serde_json::Value;

use crate::http::Response;
use crate::source::{Res, SourceError};

/// Maps a Subsonic error code to a kind.
fn code_kind(code: i64) -> SourceError {
    match code {
        40..=44 | 50 => SourceError::Auth,
        70 => SourceError::NotFound,
        _ => SourceError::Server,
    }
}

/// A Subsonic reply, or why not.
fn subsonic(body: &[u8]) -> Option<Res<Value>> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let r = v.get("subsonic-response")?.clone();
    if r.get("status").and_then(Value::as_str) == Some("ok") {
        return Some(Ok(r));
    }
    let code = r
        .get("error")
        .and_then(|e| e.get("code"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    Some(Err(code_kind(code)))
}

/// Status and body to a result. A 401/403 or a redirect that is not a
/// Subsonic reply comes from a proxy in front.
pub fn check(r: &Response) -> Res<Value> {
    match r.status {
        200..=299 => subsonic(&r.body).unwrap_or(Err(SourceError::BadReply)),
        401 | 403 => subsonic(&r.body)
            .and_then(|x| x.err())
            .map_or(Err(SourceError::ProxyAuth), Err),
        300..=399 => Err(SourceError::ProxyAuth),
        404 => Err(SourceError::NotFound),
        _ => Err(SourceError::Server),
    }
}
