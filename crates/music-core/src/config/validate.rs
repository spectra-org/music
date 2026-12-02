//! Config checks: names, URLs, the whole `[music]` section and each account.

use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::{anyhow, bail};

use super::{Account, Config, Kind, Place, Position, ProxyAuth};

/// Letters, digits, `.`, `_`, `-`; 1-64. Names go into the keyring and logs.
pub fn valid_name(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// `https://`, or `http://` to this machine only (credentials in the clear
/// must not cross a network).
pub fn check_url(url: &str) -> Result<(), String> {
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err("must start with https://".into());
    };
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    if auth.contains('@') {
        return Err("must not hold a user or password".into());
    }
    if rest.contains(['?', '#']) {
        return Err("must not hold a query or fragment".into());
    }
    let host = if auth.starts_with('[') {
        auth.split_inclusive(']').next().unwrap_or(auth)
    } else {
        auth.split(':').next().unwrap_or(auth)
    };
    if host.is_empty() {
        return Err("has no host".into());
    }
    match scheme {
        "https" => Ok(()),
        "http" if matches!(host, "127.0.0.1" | "localhost" | "[::1]") => Ok(()),
        "http" => Err("must be https:// (plain http only to localhost)".into()),
        _ => Err("must start with https://".into()),
    }
}

fn empty_path(p: &Option<PathBuf>) -> bool {
    p.as_ref().is_some_and(|p| p.as_os_str().is_empty())
}

fn empty_cmd(c: &Option<String>) -> bool {
    c.as_ref().is_some_and(|c| c.trim().is_empty())
}

impl Config {
    pub fn validate(&self) -> anyhow::Result<()> {
        self.validate_inner().map_err(|e| anyhow!("music: {e}"))
    }

    fn validate_inner(&self) -> anyhow::Result<()> {
        match (self.place, self.position) {
            (Place::Drawer, p) if !matches!(p, Position::Left | Position::Right) => {
                bail!(
                    "place = \"drawer\" needs position \"left\" or \"right\", got {:?}",
                    p.as_str()
                )
            }
            (Place::Dock, Position::Center) => {
                bail!("place = \"dock\" needs an edge or corner position, not \"center\"")
            }
            _ => {}
        }
        if self.monitor.is_empty() || self.monitor == "desc:" {
            bail!("monitor must be a role, a port or a desc: spec");
        }
        let mut seen = BTreeSet::new();
        for s in &self.home {
            if !seen.insert(*s) {
                bail!("home: {:?} is listed twice", s.as_str());
            }
        }
        if !(5..=1440).contains(&self.refresh_min) {
            bail!("refresh_min must be 5-1440, got {}", self.refresh_min);
        }
        if self.audio_rate != 0 && !(8_000..=384_000).contains(&self.audio_rate) {
            bail!(
                "audio_rate must be 0 (follow each file) or 8000-384000, got {}",
                self.audio_rate
            );
        }
        if !(20..=100_000).contains(&self.cover_cache_mb) {
            bail!(
                "cover_cache_mb must be 20-100000, got {}",
                self.cover_cache_mb
            );
        }
        if !(-60_000..=60_000).contains(&self.lyrics.offset_ms) {
            bail!(
                "lyrics: offset_ms must be -60000-60000, got {}",
                self.lyrics.offset_ms
            );
        }
        self.layout.validate()?;
        self.autoplay.validate()?;
        self.spoken.validate()?;
        self.theme.validate()?;
        self.look.validate()?;
        let mut names = BTreeSet::new();
        for a in &self.accounts {
            check_account(a)?;
            if !names.insert(a.name.as_str()) {
                bail!(
                    "accounts: name {:?} is used twice (names must be unique)",
                    a.name
                );
            }
        }
        Ok(())
    }
}

fn check_account(a: &Account) -> anyhow::Result<()> {
    if !valid_name(&a.name) {
        bail!(
            "accounts: name {:?} must be 1-64 letters, digits, '.', '_' or '-'",
            a.name
        );
    }
    let n = &a.name;
    if !matches!(a.kind, Kind::Subsonic | Kind::Audiobookshelf) {
        bail!(
            "accounts.{n}: kind = {:?} is not built yet (086: \"subsonic\" and \"audiobookshelf\" for now)",
            a.kind.as_str()
        );
    }
    check_url(&a.url).map_err(|e| anyhow!("accounts.{n}: url {e}"))?;
    if a.kind == Kind::Audiobookshelf {
        check_abs(a)?;
    } else if !a.hide_libraries.is_empty() || !a.separate_libraries.is_empty() {
        bail!(
            "accounts.{n}: hide_libraries and separate_libraries are for kind = \"audiobookshelf\""
        );
    }
    if a.username.as_ref().is_some_and(|u| u.is_empty()) {
        bail!("accounts.{n}: username must not be empty");
    }
    if a.username.is_none() && !a.uses_api_key() && a.kind == Kind::Subsonic {
        bail!("accounts.{n}: set username (or api_key_file / api_key_command)");
    }
    for (what, bad) in [
        ("password_file", empty_path(&a.password_file)),
        ("password_command", empty_cmd(&a.password_command)),
        ("api_key_file", empty_path(&a.api_key_file)),
        ("api_key_command", empty_cmd(&a.api_key_command)),
        ("proxy_password_file", empty_path(&a.proxy_password_file)),
        (
            "proxy_password_command",
            empty_cmd(&a.proxy_password_command),
        ),
    ] {
        if bad {
            bail!("accounts.{n}: {what} must not be empty");
        }
    }
    if a.proxy_username.as_ref().is_some_and(|u| u.is_empty()) {
        bail!("accounts.{n}: proxy_username must not be empty");
    }
    if a.proxy_auth == ProxyAuth::Basic {
        if a.proxy_user().is_none() {
            bail!("accounts.{n}: proxy_auth = \"basic\" needs proxy_username (or username)");
        }
        if a.proxy_same && (a.proxy_password_file.is_some() || a.proxy_password_command.is_some()) {
            bail!("accounts.{n}: proxy_same = true takes no proxy_password_file/command");
        }
        if a.proxy_same && a.uses_api_key() {
            bail!("accounts.{n}: proxy_same = true needs the server password, not an API key");
        }
    }
    if let Some(f) = &a.format
        && !((1..=16).contains(&f.len()) && f.chars().all(|c| c.is_ascii_alphanumeric()))
    {
        bail!("accounts.{n}: format must be 1-16 letters or digits");
    }
    if let Some(b) = a.max_bit_rate
        && b > 3000
    {
        bail!("accounts.{n}: max_bit_rate must be 0-3000 kbit/s, got {b}");
    }
    Ok(())
}

/// Audiobookshelf logs in with an API token (file, command or
/// the keyring), never Subsonic's user and password; a proxy in front needs
/// its own user and password.
fn check_abs(a: &Account) -> anyhow::Result<()> {
    let n = &a.name;
    for (what, set) in [
        ("username", a.username.is_some()),
        ("password_file", a.password_file.is_some()),
        ("password_command", a.password_command.is_some()),
        ("max_bit_rate", a.max_bit_rate.is_some()),
        ("format", a.format.is_some()),
    ] {
        if set {
            bail!(
                "accounts.{n}: {what} is not used by kind = \"audiobookshelf\" (it takes an API token: api_key_file, api_key_command or the keyring)"
            );
        }
    }
    for (what, list) in [
        ("hide_libraries", &a.hide_libraries),
        ("separate_libraries", &a.separate_libraries),
    ] {
        if list.len() > 64 || list.iter().any(|l| l.trim().is_empty() || l.len() > 256) {
            bail!("accounts.{n}: {what} takes up to 64 library names or ids (1-256 characters)");
        }
    }
    if let Some(l) = a.separate_libraries.iter().find(|s| {
        a.hide_libraries
            .iter()
            .any(|h| h.to_lowercase() == s.to_lowercase())
    }) {
        bail!("accounts.{n}: library {l:?} is in both hide_libraries and separate_libraries");
    }
    if a.proxy_auth == ProxyAuth::Basic {
        if a.proxy_username.is_none() {
            bail!("accounts.{n}: proxy_auth = \"basic\" needs proxy_username");
        }
        if a.proxy_same {
            bail!("accounts.{n}: proxy_same = true has no password to share with an API token");
        }
    }
    Ok(())
}
