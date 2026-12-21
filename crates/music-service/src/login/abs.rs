//! `spectra-music login --kind audiobookshelf <url>`: by default the
//! browser login (ABS's OpenID Connect, e.g. Authelia; `browser`), with
//! `--token` a pasted API token (Settings > API Keys; no echo); the app's
//! form also offers ABS's own user and password (`password`). With
//! `--proxy basic` also the proxy's user and password. Checked against the
//! server, stored in the keyring (`music/<name>`, the refresh token as
//! `music/<name>/refresh`), the config lines printed.

use std::sync::Arc;

use spectra_secret::SecretStore;

use super::{Done, LoginError, Prompt, ask};
use crate::audiobookshelf::Abs;
use crate::config::{key, proxy_key, refresh_key};
use crate::http::{Basic, Transport};
use crate::source::Provider;

pub mod browser;
pub mod error;
pub mod pkce;
pub mod server;

pub use browser::Browser;
pub use error::OidcError;

fn quoted(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// What the account logs in with, from the user.
pub struct How<'a> {
    pub name: String,
    pub url: String,
    pub user: Option<String>,
    pub proxy: bool,
    /// `--token`: a pasted API token instead of the browser.
    pub token: bool,
    /// ABS's own user and password instead of the browser.
    pub password: bool,
    pub browser: Option<Browser<'a>>,
}

fn proxy_basic(user: Option<String>, prompt: Prompt<'_>) -> Result<Basic, LoginError> {
    let u = match user {
        Some(u) => u,
        None => ask(prompt, "Proxy (Authelia) user: ", false)?,
    };
    if u.is_empty() {
        return Err(LoginError::Empty("proxy user"));
    }
    let p = ask(prompt, &format!("Proxy password for {u}: "), true)?;
    if p.is_empty() {
        return Err(LoginError::Empty("proxy password"));
    }
    Ok(Basic {
        user: u,
        password: p,
    })
}

pub(super) async fn login(
    h: How<'_>,
    transport: Transport,
    store: &Arc<dyn SecretStore>,
    prompt: Prompt<'_>,
) -> Result<Done, LoginError> {
    let How {
        name,
        url,
        user,
        proxy,
        token,
        password,
        browser,
    } = h;
    let pasted = if token {
        let t = ask(
            prompt,
            "Audiobookshelf API token (Settings > API Keys): ",
            true,
        )?;
        if t.is_empty() {
            return Err(LoginError::Empty("token"));
        }
        Some(t)
    } else {
        None
    };
    let own = if password && pasted.is_none() {
        let u = ask(prompt, "Server user: ", false)?;
        if u.is_empty() {
            return Err(LoginError::Empty("user"));
        }
        let p = ask(prompt, &format!("Server password for {u}: "), true)?;
        if p.is_empty() {
            return Err(LoginError::Empty("password"));
        }
        Some((u, p))
    } else {
        None
    };
    let basic = if proxy {
        Some(proxy_basic(user, prompt)?)
    } else {
        None
    };
    let (access, refresh, version, how) = match (pasted, own, browser) {
        (Some(t), _, _) => (t, None, None, "an API token"),
        (None, Some((u, p)), _) => {
            let got = server::password(&transport, &url, &basic, &u, &p)
                .await
                .map_err(LoginError::Oidc)?;
            (got.access, got.refresh, None, "the user and password")
        }
        (None, None, Some(b)) => {
            let got = browser::login(&url, &basic, &transport, b)
                .await
                .map_err(LoginError::Oidc)?;
            (
                got.tokens.access,
                got.tokens.refresh,
                got.version,
                "the browser login",
            )
        }
        (None, None, None) => return Err(LoginError::Input(std::io::ErrorKind::Unsupported)),
    };
    Abs::new(&url, access.clone(), basic.clone(), transport)
        .ping()
        .await
        .map_err(LoginError::Server)?;
    spectra_secret::store_new(store.as_ref(), &key(&name), &access)
        .await
        .map_err(LoginError::Keyring)?;
    // A refresh token of an earlier login would not match this one.
    match &refresh {
        Some(r) => spectra_secret::store_new(store.as_ref(), &refresh_key(&name), r).await,
        None => store.delete(&refresh_key(&name)).await.map(|_| ()),
    }
    .map_err(LoginError::Keyring)?;
    if let Some(b) = &basic {
        spectra_secret::store_new(store.as_ref(), &proxy_key(&name), &b.password)
            .await
            .map_err(LoginError::Keyring)?;
    }
    let mut config = format!(
        "[music]\nenable = true\n\n[[music.accounts]]\nname = \"{name}\"\nkind = \"audiobookshelf\"\nurl = \"{url}\"\n"
    );
    if let Some(b) = &basic {
        config.push_str(&format!(
            "proxy_auth = \"basic\"\nproxy_username = \"{}\"\n",
            quoted(&b.user)
        ));
    }
    Ok(Done {
        name,
        user: how.into(),
        server_version: version,
        config,
    })
}

#[cfg(test)]
mod tests;
