//! `spectra music login <url>`: asks for the passwords (no echo),
//! checks them against the server (`ping`), stores them in the keyring and
//! prints the config lines to add. It never writes the config file.
//! Also `logout`.

use std::fmt;
use std::sync::Arc;

use spectra_secret::{SecretError, SecretStore};

use crate::config::{check_url, key, proxy_key, refresh_key, valid_name};
use crate::http::{Basic, Transport};
use crate::source::{Provider, SourceError};
use crate::subsonic::{Creds, Salt, Subsonic};

/// Asks the user: `(question, secret)` -> the answer (secret: no echo).
pub type Prompt<'a> = &'a mut dyn FnMut(&str, bool) -> std::io::Result<String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginError {
    BadName,
    BadUrl(String),
    Empty(&'static str),
    Input(std::io::ErrorKind),
    Server(SourceError),
    Keyring(SecretError),
    /// The browser login (Audiobookshelf).
    Oidc(abs::OidcError),
}

impl fmt::Display for LoginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName => f.write_str("--name must be 1-64 letters, digits, '.', '_' or '-'"),
            Self::BadUrl(e) => write!(f, "the url {e}"),
            Self::Empty(what) => write!(f, "no {what} given"),
            Self::Input(k) => write!(f, "cannot read the answer ({k})"),
            Self::Server(e) => f.write_str(match e {
                SourceError::Auth => "the server refused the user or password (nothing stored)",
                SourceError::ProxyAuth => {
                    "the proxy in front (Authelia) refused; check the proxy user and password, or --proxy (nothing stored)"
                }
                SourceError::NotFound => "no Subsonic API at that address (nothing stored)",
                SourceError::BadReply => {
                    "the answer was not a Subsonic reply; a proxy login page? try --proxy basic (nothing stored)"
                }
                SourceError::Timeout | SourceError::Network => {
                    "the server could not be reached (nothing stored)"
                }
                SourceError::Server => "the server answered with an error (nothing stored)",
                SourceError::Unsupported => "the server can't do that (nothing stored)",
            }),
            Self::Oidc(e) => write!(f, "{e} (nothing stored)"),
            Self::Keyring(e) => write!(
                f,
                "{e}: the password was not stored; use password_file or password_command instead"
            ),
        }
    }
}

impl std::error::Error for LoginError {}

pub struct Login {
    pub name: String,
    pub url: String,
    pub user: Option<String>,
    pub proxy: bool,
    /// `--kind audiobookshelf`: an API token, not a password.
    pub abs: bool,
    /// With `abs`: `--token` (paste an API token) instead of the browser.
    pub token: bool,
    /// With `abs`: its own user and password (`local` on in ABS) instead
    /// of the browser (the app's form; the CLI has the browser and `--token`).
    pub password: bool,
}

pub struct Done {
    pub name: String,
    pub user: String,
    pub server_version: Option<String>,
    /// The lines to add to config.toml.
    pub config: String,
}

fn ask(prompt: Prompt<'_>, q: &str, secret: bool) -> Result<String, LoginError> {
    let a = prompt(q, secret).map_err(|e| LoginError::Input(e.kind()))?;
    Ok(if secret {
        a.trim_end_matches(['\n', '\r']).to_string()
    } else {
        a.trim().to_string()
    })
}

pub async fn login(
    l: Login,
    transport: Transport,
    salt: Salt,
    store: &Arc<dyn SecretStore>,
    prompt: Prompt<'_>,
    browser: Option<abs::Browser<'_>>,
) -> Result<Done, LoginError> {
    if !valid_name(&l.name) {
        return Err(LoginError::BadName);
    }
    let url = l.url.trim().trim_end_matches('/').to_string();
    check_url(&url).map_err(LoginError::BadUrl)?;
    if l.abs {
        let how = abs::How {
            name: l.name,
            url,
            user: l.user,
            proxy: l.proxy,
            token: l.token,
            password: l.password,
            browser,
        };
        return abs::login(how, transport, store, prompt).await;
    }
    let user = match l.user {
        Some(u) => u,
        None => ask(prompt, "Server user: ", false)?,
    };
    if user.is_empty() {
        return Err(LoginError::Empty("user"));
    }
    let password = ask(prompt, &format!("Server password for {user}: "), true)?;
    if password.is_empty() {
        return Err(LoginError::Empty("password"));
    }
    let mut proxy_user = None;
    let mut proxy_password = None;
    if l.proxy {
        let u = ask(prompt, &format!("Proxy (Authelia) user [{user}]: "), false)?;
        let p = ask(
            prompt,
            "Proxy password (empty: the same as the server's): ",
            true,
        )?;
        proxy_user = Some(if u.is_empty() { user.clone() } else { u });
        proxy_password = (!p.is_empty()).then_some(p);
    }
    let basic = proxy_user.as_ref().map(|u| Basic {
        user: u.clone(),
        password: proxy_password.clone().unwrap_or_else(|| password.clone()),
    });
    let client = Subsonic::new(
        &url,
        Creds::Token {
            user: user.clone(),
            password: password.clone(),
        },
        basic,
        transport,
        salt,
    );
    let info = client.ping().await.map_err(LoginError::Server)?;
    spectra_secret::store_new(store.as_ref(), &key(&l.name), &password)
        .await
        .map_err(LoginError::Keyring)?;
    if let Some(p) = &proxy_password {
        spectra_secret::store_new(store.as_ref(), &proxy_key(&l.name), p)
            .await
            .map_err(LoginError::Keyring)?;
    }
    let mut config = format!(
        "[music]\nenable = true\n\n[[music.accounts]]\nname = \"{}\"\nurl = \"{url}\"\nusername = \"{}\"\n",
        l.name,
        user.replace('\\', "\\\\").replace('"', "\\\"")
    );
    if let Some(pu) = &proxy_user {
        config.push_str("proxy_auth = \"basic\"\n");
        if *pu != user {
            config.push_str(&format!(
                "proxy_username = \"{}\"\n",
                pu.replace('\\', "\\\\").replace('"', "\\\"")
            ));
        }
        if proxy_password.is_none() {
            config.push_str("proxy_same = true\n");
        }
    }
    Ok(Done {
        name: l.name,
        user,
        server_version: info.version,
        config,
    })
}

/// Removes both passwords; true if there was one.
pub async fn logout(store: &Arc<dyn SecretStore>, name: &str) -> Result<bool, LoginError> {
    if !valid_name(name) {
        return Err(LoginError::BadName);
    }
    let a = store
        .delete(&key(name))
        .await
        .map_err(LoginError::Keyring)?;
    let b = store
        .delete(&proxy_key(name))
        .await
        .map_err(LoginError::Keyring)?;
    let c = store
        .delete(&refresh_key(name))
        .await
        .map_err(LoginError::Keyring)?;
    Ok(a || b || c)
}

pub mod abs;

#[cfg(test)]
mod tests;
