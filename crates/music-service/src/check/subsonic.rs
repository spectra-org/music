//! Subsonic: `ping` with the credentials (or none): the server's type and
//! version, OpenSubsonic, and whether the user and password were taken.

use serde_json::Value;
use spectra_music_core::model::MusicAccountCheck;

use super::{Target, in_front, timed};
use crate::http::{Request, Transport};
use crate::subsonic::{Creds, Salt};
use crate::subsonic::{encode, token};

fn query(creds: &Option<Creds>, salt: &Salt) -> String {
    let mut q = "v=1.16.1&c=spectra&f=json".to_string();
    match creds {
        Some(Creds::Token { user, password }) => {
            let s = salt();
            q.push_str(&format!(
                "&u={}&t={}&s={}",
                encode(user),
                token(password, &s),
                encode(&s)
            ));
        }
        Some(Creds::ApiKey(k)) => q.push_str(&format!("&apiKey={}", encode(k))),
        None => {}
    }
    q
}

/// "navidrome" -> "Navidrome".
fn title(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

pub(super) async fn run(
    t: &Transport,
    salt: &Salt,
    target: &Target,
    mut c: MusicAccountCheck,
) -> MusicAccountCheck {
    let url = format!(
        "{}/rest/ping.view?{}",
        target.url,
        query(&target.creds, salt)
    );
    let Some(r) = timed(t, Request::get(url, target.basic.clone()), &mut c).await else {
        return c;
    };
    if let Some(p) = in_front(&r, &target.basic, "not_subsonic") {
        c.problem = Some(p.into());
        return c;
    }
    let reply = serde_json::from_slice::<Value>(&r.body)
        .ok()
        .and_then(|v| v.get("subsonic-response").cloned());
    let Some(v) = reply else {
        // A page (a web UI, a login portal) or other JSON: not the API.
        c.problem = Some("not_subsonic".into());
        return c;
    };
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("Subsonic");
    // Navidrome says "0.64.2 (v0.64.2)": the number only.
    let version = v
        .get("serverVersion")
        .and_then(Value::as_str)
        .map(|s| s.split(" (").next().unwrap_or(s));
    c.server = Some(
        match version {
            Some(ver) => format!(
                "{} {}",
                title(kind),
                ver.chars().take(32).collect::<String>()
            ),
            None => title(kind),
        }
        .chars()
        .take(64)
        .collect(),
    );
    c.open_subsonic = v.get("openSubsonic").and_then(Value::as_bool) == Some(true);
    if v.get("status").and_then(Value::as_str) == Some("ok") {
        c.ok = true;
        return c;
    }
    let code = v
        .get("error")
        .and_then(|e| e.get("code"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    match (code, target.creds.is_some()) {
        // Without credentials a server says they are missing or wrong.
        (10 | 40 | 41 | 42 | 43 | 44, false) => {
            c.ok = true;
            c.warn = Some("unchecked".into());
        }
        (40..=44 | 50, true) => c.problem = Some("auth".into()),
        _ => c.problem = Some("server".into()),
    }
    c
}
