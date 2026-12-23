//! The `[[accounts]]` lines an account would have in music.toml.

use super::*;

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn list(v: &[String]) -> String {
    let items: Vec<String> = v.iter().map(|s| quoted(s)).collect();
    format!("[{}]", items.join(", "))
}

/// The `[[accounts]]` lines (music.toml) of an account as it is now, the
/// app's changes folded in ("Copy config"). Secrets are never in them.
pub fn config_lines(e: &Entry) -> String {
    let a = &e.account;
    let mut s = format!("[[accounts]]\nname = {}\n", quoted(&a.name));
    if a.kind != Kind::Subsonic {
        s.push_str(&format!("kind = {}\n", quoted(a.kind.as_str())));
    }
    s.push_str(&format!("url = {}\n", quoted(&a.url)));
    let mut opt = |k: &str, v: &Option<String>| {
        if let Some(v) = v {
            s.push_str(&format!("{k} = {}\n", quoted(v)));
        }
    };
    opt("username", &a.username);
    if a.proxy_auth == ProxyAuth::Basic {
        s.push_str("proxy_auth = \"basic\"\n");
    }
    let mut opt = |k: &str, v: &Option<String>| {
        if let Some(v) = v {
            s.push_str(&format!("{k} = {}\n", quoted(v)));
        }
    };
    opt("proxy_username", &a.proxy_username);
    if a.proxy_same {
        s.push_str("proxy_same = true\n");
    }
    for (k, v) in [
        ("password_file", a.password_file.as_ref()),
        ("api_key_file", a.api_key_file.as_ref()),
        ("proxy_password_file", a.proxy_password_file.as_ref()),
    ] {
        if let Some(p) = v {
            s.push_str(&format!("{k} = {}\n", quoted(&p.display().to_string())));
        }
    }
    for (k, v) in [
        ("password_command", &a.password_command),
        ("api_key_command", &a.api_key_command),
        ("proxy_password_command", &a.proxy_password_command),
        ("format", &a.format),
    ] {
        if let Some(v) = v {
            s.push_str(&format!("{k} = {}\n", quoted(v)));
        }
    }
    if let Some(r) = a.max_bit_rate {
        s.push_str(&format!("max_bit_rate = {r}\n"));
    }
    if !a.hide_libraries.is_empty() {
        s.push_str(&format!("hide_libraries = {}\n", list(&a.hide_libraries)));
    }
    if !a.separate_libraries.is_empty() {
        s.push_str(&format!(
            "separate_libraries = {}\n",
            list(&a.separate_libraries)
        ));
    }
    if !e.enabled {
        s.push_str("# turned off in the app (remove the account to keep it off)\n");
    }
    if !e.auto_sync {
        s.push_str("# automatic sync paused in the app\n");
    }
    s
}
