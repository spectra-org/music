//! A server account (`[[accounts]]`) and its keyring keys.

use std::path::PathBuf;

use serde::Deserialize;

use super::{Kind, ProxyAuth};

#[derive(Deserialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Account {
    /// The account's name: unique, used in ids and the keyring key
    /// (`music/<name>`).
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// The server's base address (the one the web UI has), https.
    pub url: String,
    /// Subsonic user; not needed with an API key.
    #[serde(default)]
    pub username: Option<String>,
    /// A file holding the server password (trimmed); else
    /// `password_command`, else the keyring.
    #[serde(default)]
    pub password_file: Option<PathBuf>,
    /// A shell command (`sh -c`) that prints the server password.
    #[serde(default)]
    pub password_command: Option<String>,
    /// OpenSubsonic API key (Navidrome 0.55+), used instead of the password.
    #[serde(default)]
    pub api_key_file: Option<PathBuf>,
    /// A shell command that prints the API key (Audiobookshelf: its API
    /// token); `api_key_file` goes first, then this, then the keyring.
    #[serde(default)]
    pub api_key_command: Option<String>,
    #[serde(default)]
    pub proxy_auth: ProxyAuth,
    /// The proxy's user (default: `username`).
    #[serde(default)]
    pub proxy_username: Option<String>,
    /// A file holding the proxy password (with `proxy_auth = "basic"`).
    #[serde(default)]
    pub proxy_password_file: Option<PathBuf>,
    /// A shell command that prints the proxy password.
    #[serde(default)]
    pub proxy_password_command: Option<String>,
    /// The proxy takes the server's password (one secret, not two).
    #[serde(default)]
    pub proxy_same: bool,
    /// Stream transcoding (Subsonic `maxBitRate`, kbit/s; 0 = as stored).
    #[serde(default)]
    pub max_bit_rate: Option<u32>,
    /// Stream format (Subsonic `format`, e.g. "opus", "mp3", "raw").
    #[serde(default)]
    pub format: Option<String>,
    /// Audiobookshelf libraries (names or ids) left out entirely: never
    /// synced or listed; their stored items go at the next sync.
    #[serde(default)]
    pub hide_libraries: Vec<String>,
    /// Audiobookshelf libraries (names or ids) kept apart: their own
    /// sidebar entry and page, left out of the merged pages and Home.
    #[serde(default)]
    pub separate_libraries: Vec<String>,
}

impl Account {
    /// The keyring key of the server password.
    pub fn key(&self) -> String {
        key(&self.name)
    }

    /// The keyring key of the proxy password.
    pub fn proxy_key(&self) -> String {
        proxy_key(&self.name)
    }

    /// The keyring key of an Audiobookshelf refresh token (browser login).
    pub fn refresh_key(&self) -> String {
        refresh_key(&self.name)
    }

    /// The proxy user: `proxy_username`, else `username`.
    pub fn proxy_user(&self) -> Option<&str> {
        self.proxy_username.as_deref().or(self.username.as_deref())
    }

    pub fn uses_api_key(&self) -> bool {
        self.api_key_file.is_some() || self.api_key_command.is_some()
    }
}

/// A library entry of the config (`hide_libraries`, `separate_libraries`)
/// names this library: its id exactly, or its name in any case.
pub fn names_library(entry: &str, id: &str, name: &str) -> bool {
    entry == id || entry.to_lowercase() == name.to_lowercase()
}

/// Keyring keys live beside the calendar's account names, so they carry a
/// prefix: `music/<name>` and `music/<name>/proxy`.
pub fn key(name: &str) -> String {
    format!("music/{name}")
}

pub fn proxy_key(name: &str) -> String {
    format!("music/{name}/proxy")
}

pub fn refresh_key(name: &str) -> String {
    format!("music/{name}/refresh")
}
