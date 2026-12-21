//! Audiobookshelf: `/status` (is it ABS, its version, whether the browser
//! sign-in is on) and, with a token, `/api/me`.

use serde_json::Value;
use spectra_music_core::model::MusicAccountCheck;

use super::{Target, html, in_front, timed};
use crate::http::{Request, Transport};
use crate::subsonic::Creds;

pub(super) async fn run(
    t: &Transport,
    target: &Target,
    mut c: MusicAccountCheck,
) -> MusicAccountCheck {
    let status = Request::get(format!("{}/status", target.url), target.basic.clone());
    let Some(r) = timed(t, status, &mut c).await else {
        return c;
    };
    if let Some(p) = in_front(&r, target, "not_abs") {
        c.problem = Some(p.into());
        return c;
    }
    let v = serde_json::from_slice::<Value>(&r.body).ok();
    let is_abs = v
        .as_ref()
        .and_then(|v| v.get("app"))
        .and_then(Value::as_str)
        == Some("audiobookshelf");
    if !is_abs {
        c.problem = Some("not_abs".into());
        return c;
    }
    let v = v.unwrap_or_default();
    let version = v.get("serverVersion").and_then(Value::as_str);
    c.server = Some(match version {
        Some(ver) => format!(
            "Audiobookshelf {}",
            ver.chars().take(32).collect::<String>()
        ),
        None => "Audiobookshelf".into(),
    });
    let method = |name: &str| {
        v.get("authMethods")
            .and_then(Value::as_array)
            .is_some_and(|m| m.iter().any(|x| x.as_str() == Some(name)))
    };
    c.openid = method("openid");
    c.local = method("local");
    let Some(Creds::ApiKey(token)) = &target.creds else {
        c.ok = true;
        if !c.openid {
            c.warn = Some("no_openid".into());
        }
        return c;
    };
    // The token: a header, or `?token=` while a proxy takes the header.
    let mut me = Request::get(
        if target.basic.is_some() {
            format!(
                "{}/api/me?token={}",
                target.url,
                crate::subsonic::encode(token)
            )
        } else {
            format!("{}/api/me", target.url)
        },
        target.basic.clone(),
    );
    if target.basic.is_none() {
        me.bearer = Some(token.clone());
    }
    let Some(r) = timed(t, me, &mut c).await else {
        return c;
    };
    match r.status {
        200 => c.ok = true,
        401 | 403 if html(&r) && target.basic.is_some() => c.problem = Some("proxy_auth".into()),
        401 | 403 => c.problem = Some("auth".into()),
        _ => c.problem = Some("server".into()),
    }
    c
}
