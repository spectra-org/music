//! Account login: an account's secrets resolved and the Subsonic
//! client made from them.

use super::*;
use crate::audiobookshelf::auth::{Keep, Shared, Tokens};

/// An account's secrets, resolved: an API key or the password (token
/// auth), and with `proxy_auth = "basic"` the proxy's credentials.
pub async fn login(
    a: &Account,
    secrets: &Arc<dyn SecretStore>,
) -> Result<(Creds, Option<Basic>), PasswordError> {
    let creds = if a.uses_api_key() || a.kind == crate::config::Kind::Audiobookshelf {
        // Audiobookshelf: its API token, from a file, a command or the
        // keyring (`music/<name>`).

        Creds::ApiKey(
            resolve(
                a.api_key_file.as_deref(),
                a.api_key_command.as_deref(),
                &a.key(),
                secrets,
            )
            .await?,
        )
    } else {
        Creds::Token {
            user: a.username.clone().unwrap_or_default(),
            password: resolve(
                a.password_file.as_deref(),
                a.password_command.as_deref(),
                &a.key(),
                secrets,
            )
            .await?,
        }
    };
    let proxy = match a.proxy_auth {
        ProxyAuth::None => None,
        ProxyAuth::Basic => {
            let password = match (&creds, a.proxy_same) {
                (Creds::Token { password, .. }, true) => password.clone(),
                _ => {
                    resolve(
                        a.proxy_password_file.as_deref(),
                        a.proxy_password_command.as_deref(),
                        &a.proxy_key(),
                        secrets,
                    )
                    .await?
                }
            };
            Some(Basic {
                user: a.proxy_user().unwrap_or_default().to_string(),
                password,
            })
        }
    };
    Ok((creds, proxy))
}

/// The Subsonic client for an account and its resolved secrets.
pub fn subsonic(
    a: &Account,
    creds: Creds,
    proxy: Option<Basic>,
    transport: Transport,
    salt: Salt,
) -> Subsonic {
    let mut s = Subsonic::new(&a.url, creds, proxy, transport, salt);
    s.max_bit_rate = a.max_bit_rate;
    s.format = a.format.clone();
    s
}

/// The Subsonic client for an account, its secrets resolved.
pub async fn open(
    a: &Account,
    secrets: &Arc<dyn SecretStore>,
    transport: Transport,
    salt: Salt,
) -> Result<Subsonic, PasswordError> {
    let (creds, proxy) = login(a, secrets).await?;
    Ok(subsonic(a, creds, proxy, transport, salt))
}

/// The provider for an account: Subsonic or Audiobookshelf, by `kind`,
/// named after the account; `tokens`: a browser login's (`abs_tokens`).
pub fn provider(
    a: &Account,
    creds: Creds,
    proxy: Option<Basic>,
    transport: Transport,
    salt: Salt,
    tokens: Shared,
) -> Arc<dyn crate::source::Provider> {
    match (a.kind, creds) {
        (crate::config::Kind::Audiobookshelf, Creds::ApiKey(token)) => {
            let abs = crate::audiobookshelf::Abs::new(&a.url, token, proxy, transport)
                .with_libraries(a.hide_libraries.clone(), a.separate_libraries.clone());
            let abs = match tokens.0 {
                Some(t) => abs.with_tokens(t),
                None => abs,
            };
            Arc::new(abs.named(&a.name))
        }
        (_, creds) => Arc::new(subsonic(a, creds, proxy, transport, salt).named(&a.name)),
    }
}

/// An Audiobookshelf account's token when it came from the browser login:
///its refresh token is in the keyring (`music/<name>/refresh`), so
/// it is renewed and kept there. API tokens (also from a file or a
/// command) stay as they are.
pub async fn abs_tokens(a: &Account, creds: &Creds, secrets: &Arc<dyn SecretStore>) -> Shared {
    let (crate::config::Kind::Audiobookshelf, Creds::ApiKey(access)) = (a.kind, creds) else {
        return Shared::default();
    };
    if a.uses_api_key() {
        return Shared::default();
    }
    match secrets.get(&a.refresh_key()).await {
        Ok(Some(refresh)) if !refresh.is_empty() => Shared(Some(Tokens::renewing(
            access.clone(),
            refresh,
            Some(Keep {
                store: secrets.clone(),
                access_key: a.key(),
                refresh_key: a.refresh_key(),
            }),
        ))),
        _ => Shared::default(),
    }
}

#[cfg(test)]
mod tests {
    use spectra_secret::FakeStore;

    use super::*;

    fn account(extra: &str) -> Account {
        let c: Config = toml::from_str(&format!(
            "[[accounts]]\nname = \"books\"\nkind = \"audiobookshelf\"\nurl = \"https://abs.example.invalid\"\n{extra}"
        ))
        .unwrap();
        c.validate().unwrap();
        c.accounts[0].clone()
    }

    fn keyring(items: &[(&str, &str)]) -> Arc<dyn SecretStore> {
        let s = FakeStore::default();
        for (k, v) in items {
            s.items.lock().unwrap().insert(k.to_string(), v.to_string());
        }
        Arc::new(s)
    }

    #[spectra_rt::test]
    async fn browser_login_tokens_renew_api_tokens_stay() {
        let a = account("");
        let both = keyring(&[("music/books", "a1"), ("music/books/refresh", "r1")]);
        let (creds, _) = login(&a, &both).await.unwrap();
        let t = abs_tokens(&a, &creds, &both).await.0.unwrap();
        assert!(t.renews());
        assert_eq!(t.access(), "a1");
        // An API token (no refresh token), or one from a file: fixed.
        let only = keyring(&[("music/books", "tok")]);
        let (creds, _) = login(&a, &only).await.unwrap();
        assert!(abs_tokens(&a, &creds, &only).await.0.is_none());
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("k");
        std::fs::write(&f, "tok").unwrap();
        let a = account(&format!("api_key_file = \"{}\"", f.display()));
        let (creds, _) = login(&a, &both).await.unwrap();
        assert!(abs_tokens(&a, &creds, &both).await.0.is_none());
    }
}
