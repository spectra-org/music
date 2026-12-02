//! An account the app owns: added in the app or by
//! `spectra-music login`, or adopted from music.toml once. What
//! `[[accounts]]` would say, never a secret (a password file or command is
//! a reference, kept for adopted accounts).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::super::{Account, Kind, ProxyAuth, check_url, valid_name};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct Added {
    pub name: String,
    /// `subsonic` or `audiobookshelf` (only built kinds).
    pub kind: String,
    pub url: String,
    pub username: Option<String>,
    pub proxy_auth: bool,
    pub proxy_username: Option<String>,
    pub proxy_same: bool,
    // ---- what an adopted music.toml account may carry ----
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_password_file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_password_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_bit_rate: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hide_libraries: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub separate_libraries: Vec<String>,
    /// Copied from music.toml once: stays when music.toml drops it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adopted: bool,
}

impl Added {
    fn kind(&self) -> Option<Kind> {
        match self.kind.as_str() {
            "subsonic" => Some(Kind::Subsonic),
            "audiobookshelf" => Some(Kind::Audiobookshelf),
            _ => None,
        }
    }

    pub(super) fn account(&self) -> Option<Account> {
        Some(Account {
            name: self.name.clone(),
            kind: self.kind()?,
            url: self.url.clone(),
            username: self.username.clone(),
            password_file: self.password_file.clone(),
            password_command: self.password_command.clone(),
            api_key_file: self.api_key_file.clone(),
            api_key_command: self.api_key_command.clone(),
            proxy_auth: if self.proxy_auth {
                ProxyAuth::Basic
            } else {
                ProxyAuth::None
            },
            proxy_username: self.proxy_username.clone(),
            proxy_password_file: self.proxy_password_file.clone(),
            proxy_password_command: self.proxy_password_command.clone(),
            proxy_same: self.proxy_same,
            max_bit_rate: self.max_bit_rate,
            format: self.format.clone(),
            hide_libraries: self.hide_libraries.clone(),
            separate_libraries: self.separate_libraries.clone(),
        })
    }

    /// A music.toml account as the app keeps it (adoption).
    pub fn from_config(a: &Account) -> Self {
        Self {
            name: a.name.clone(),
            kind: a.kind.as_str().into(),
            url: a.url.clone(),
            username: a.username.clone(),
            proxy_auth: a.proxy_auth == ProxyAuth::Basic,
            proxy_username: a.proxy_username.clone(),
            proxy_same: a.proxy_same,
            password_file: a.password_file.clone(),
            password_command: a.password_command.clone(),
            api_key_file: a.api_key_file.clone(),
            api_key_command: a.api_key_command.clone(),
            proxy_password_file: a.proxy_password_file.clone(),
            proxy_password_command: a.proxy_password_command.clone(),
            max_bit_rate: a.max_bit_rate,
            format: a.format.clone(),
            hide_libraries: a.hide_libraries.clone(),
            separate_libraries: a.separate_libraries.clone(),
            adopted: false,
        }
    }

    /// Why it can't be added: a kind of error (`bad_name`, `bad_url`,
    /// `bad_kind`).
    pub fn check(&self) -> Result<(), &'static str> {
        if !valid_name(&self.name) {
            return Err("bad_name");
        }
        if self.kind().is_none() {
            return Err("bad_kind");
        }
        check_url(&self.url).map_err(|_| "bad_url")
    }
}

/// The fields a music.toml account sets (locked in the app): `name`,
/// `kind`, and every key it gives a value.
pub fn locked_fields(a: &Account) -> Vec<String> {
    let v = serde_json::to_value(Added::from_config(a)).unwrap_or_default();
    let mut out = vec!["name".to_string(), "kind".to_string()];
    if let serde_json::Value::Object(m) = v {
        for (k, v) in m {
            let set = !matches!(v, serde_json::Value::Null | serde_json::Value::Bool(false));
            if set && k != "name" && k != "kind" {
                out.push(k);
            }
        }
    }
    out
}
