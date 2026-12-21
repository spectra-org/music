//! Signing in for the app: the logins `spectra-music login` runs
//! (Subsonic password checked with a ping; Audiobookshelf browser login or
//! a pasted token; secrets to the keyring), here with the form's answers
//! instead of a terminal. A login runs on a thread of its own (it awaits
//! the browser for up to 5 minutes); the app follows it in
//! `state.music.signin` and opens the browser address it shows.

use std::sync::Arc;

use spectra_music_core::config::overlay::Added;
use spectra_music_core::config::{Account, Kind, ProxyAuth};
use spectra_music_core::model::{MusicAccountForm, MusicSignIn};
use spectra_rt::sync::mpsc::{self, UnboundedSender};
use spectra_secret::SecretStore;

use crate::cli::oauth;
use crate::http::Transport;
use crate::login::abs::OidcError;
use crate::login::abs::browser::{APP_REDIRECT, Browser, PASTE_REDIRECT, WAIT};
use crate::login::{self, Login, LoginError};
use crate::subsonic::Salt;

/// A sign-in that runs: what the app sees, where pasted addresses go.
/// Dropped: the login is cancelled.
pub(in crate::run) struct SignInRun {
    pub info: MusicSignIn,
    pub round: u64,
    pub paste: UnboundedSender<String>,
    /// Added once the login worked (`account_add`); `None`: an account
    /// signs in again.
    pub add: Option<Added>,
    _cancel: UnboundedSender<()>,
}

/// What a login comes back with: the server version, or an error kind.
pub(in crate::run) type Outcome = Result<Option<String>, &'static str>;

/// The kind the app shows for a failed login (never server text).
pub(in crate::run) fn kind(e: &LoginError) -> &'static str {
    match e {
        LoginError::BadName => "bad_name",
        LoginError::BadUrl(_) => "bad_url",
        LoginError::Empty(_) => "empty",
        LoginError::Input(_) => "input",
        LoginError::Server(s) => s.kind(),
        LoginError::Keyring(_) => "keyring",
        LoginError::Oidc(o) => match o {
            OidcError::Net => "network",
            OidcError::NotAbs => "bad_reply",
            OidcError::ProxyInFront => "proxy_in_front",
            OidcError::ProxyRefused => "proxy_auth",
            OidcError::NoOpenId => "no_openid",
            OidcError::RedirectRejected(_) => "redirect_rejected",
            OidcError::Refused(_) | OidcError::NotAllowed => "auth",
            OidcError::SessionLost => "session_lost",
            OidcError::WrongPassword => "wrong_password",
            OidcError::Denied(_) => "denied",
            OidcError::TimedOut(_) => "timed_out",
            OidcError::BadReply => "bad_reply",
        },
    }
}

/// What `login` asks, answered from the form (the CLI asks the terminal).
fn answers(f: &MusicAccountForm) -> impl FnMut(&str, bool) -> std::io::Result<String> + use<> {
    let f = f.clone();
    move |q: &str, _| {
        let s = |v: &Option<String>| v.clone().unwrap_or_default();
        Ok(if q.starts_with("Server user") {
            s(&f.username)
        } else if q.starts_with("Server password") {
            s(&f.password)
        } else if q.starts_with("Proxy (Authelia) user") {
            s(&f.proxy_username)
        } else if q.starts_with("Proxy password (empty") {
            // Subsonic: empty is the server's password (`proxy_same`).
            s(&f.proxy_password)
        } else if q.starts_with("Proxy password") {
            // Audiobookshelf has no server password: the proxy's is asked.
            f.proxy_password
                .clone()
                .filter(|p| !p.is_empty())
                .or_else(|| f.password.clone().filter(|_| f.method != "password"))
                .unwrap_or_default()
        } else if q.starts_with("Audiobookshelf API token") {
            s(&f.token)
        } else {
            return Err(std::io::ErrorKind::Unsupported.into());
        })
    }
}

/// The login for a new account from the form; `Added` is what goes to
/// the overlay once it worked.
pub(in crate::run) fn for_new(f: &MusicAccountForm) -> Result<(Login, Added), &'static str> {
    let abs = match f.kind.as_str() {
        "subsonic" | "" => false,
        "audiobookshelf" => true,
        _ => return Err("bad_kind"),
    };
    let url = f.url.trim().trim_end_matches('/').to_string();
    let user = f.username.clone().filter(|u| !u.trim().is_empty());
    let proxy_user = f.proxy_username.clone().filter(|u| !u.trim().is_empty());
    let added = Added {
        name: f.name.trim().to_string(),
        kind: if abs { "audiobookshelf" } else { "subsonic" }.into(),
        url: url.clone(),
        username: if abs { None } else { user.clone() },
        proxy_auth: f.proxy,
        proxy_username: if abs {
            proxy_user
                .clone()
                .or(user.clone().filter(|_| f.method != "password"))
        } else {
            proxy_user.clone()
        },
        proxy_same: f.proxy && !abs && f.proxy_password.as_deref().unwrap_or("").is_empty(),
        ..Default::default()
    };
    added.check()?;
    if !abs && user.is_none() {
        return Err("empty");
    }
    let login = Login {
        name: added.name.clone(),
        url,
        user: if abs {
            added.proxy_username.clone()
        } else {
            user
        },
        proxy: f.proxy,
        abs,
        token: abs && f.method == "token",
        password: abs && f.method == "password",
    };
    Ok((login, added))
}

/// The login for an account there already ("Sign in again"); only one
/// whose secrets are in the keyring.
pub(in crate::run) fn for_existing(
    a: &Account,
    f: &MusicAccountForm,
) -> Result<Login, &'static str> {
    if a.password_file.is_some()
        || a.password_command.is_some()
        || a.uses_api_key()
        || a.proxy_password_file.is_some()
        || a.proxy_password_command.is_some()
    {
        return Err("not_keyring");
    }
    let abs = a.kind == Kind::Audiobookshelf;
    if !abs && a.kind != Kind::Subsonic {
        return Err("bad_kind");
    }
    let proxy = a.proxy_auth == ProxyAuth::Basic;
    Ok(Login {
        name: a.name.clone(),
        url: a.url.clone(),
        user: if abs {
            a.proxy_user().map(Into::into)
        } else {
            a.username.clone()
        },
        proxy,
        abs,
        token: abs && f.method == "token",
        password: abs && f.method == "password",
    })
}

/// Everything a login needs from the service.
pub(in crate::run) struct Ctx {
    pub transport: Transport,
    pub salt: Salt,
    pub secrets: Arc<dyn SecretStore>,
}

/// Starts a login on its own thread. `url` gets the browser address (the
/// app opens it), `done` the outcome. Dropping the returned run cancels it.
pub(in crate::run) fn start(
    login: Login,
    form: &MusicAccountForm,
    ctx: Ctx,
    round: u64,
    add: Option<Added>,
    url: impl Fn(String, String) + Send + 'static,
    done: impl FnOnce(Outcome) + Send + 'static,
) -> SignInRun {
    let (paste, back) = mpsc::unbounded_channel::<String>();
    let (cancel, mut cancelled) = mpsc::unbounded_channel::<()>();
    let browser_login = login.abs && !login.token && !login.password;
    let redirect = if oauth::handler_installed(&|k| std::env::var_os(k)) {
        APP_REDIRECT
    } else {
        PASTE_REDIRECT
    };
    let info = MusicSignIn {
        account: login.name.clone(),
        step: "checking".into(),
        // Known at once: an ABS that refuses it is told which to allow.
        redirect: browser_login.then(|| redirect.to_string()),
        ..Default::default()
    };
    let mut prompt = answers(form);
    let handback = paste.clone();
    std::thread::spawn(move || {
        let out = spectra_rt::block_on(async move {
            // The link handler hands the address back here, as to the CLI.
            let _listening = match (
                browser_login,
                spectra_music_core::paths::login_socket(&spectra_music_core::paths::env),
            ) {
                (true, Some(p)) => oauth::listen(&p, handback).await.ok(),
                _ => None,
            };
            let mut open = |u: &str| {
                url(u.to_string(), redirect.to_string());
                Ok(())
            };
            let mut say = |_: &str| {};
            let browser = browser_login.then(|| Browser {
                open: &mut open,
                paste: Box::new(|| {}),
                back,
                redirect: redirect.into(),
                wait: WAIT,
                say: &mut say,
            });
            let run = login::login(
                login,
                ctx.transport,
                ctx.salt,
                &ctx.secrets,
                &mut prompt,
                browser,
            );
            spectra_rt::select! {
                r = run => Some(r.map(|d| d.server_version).map_err(|e| kind(&e))),
                _ = cancelled.recv() => None,
            }
        });
        if let Some(o) = out {
            done(o);
        }
    });
    SignInRun {
        info,
        round,
        paste,
        add,
        _cancel: cancel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> MusicAccountForm {
        MusicAccountForm {
            kind: "subsonic".into(),
            name: "two".into(),
            url: "https://two.example.net/".into(),
            username: Some("me".into()),
            password: Some("pw".into()),
            ..Default::default()
        }
    }

    #[test]
    fn a_new_subsonic_account() {
        let (l, a) = for_new(&form()).unwrap();
        assert_eq!(l.url, "https://two.example.net");
        assert_eq!(l.user.as_deref(), Some("me"));
        assert!(!l.abs && !l.proxy);
        assert_eq!(a.username.as_deref(), Some("me"));
        assert!(!a.proxy_same);
        let mut f = form();
        f.proxy = true;
        let (_, a) = for_new(&f).unwrap();
        assert!(a.proxy_auth && a.proxy_same, "no proxy password: the same");
        f.username = None;
        assert_eq!(for_new(&f).err(), Some("empty"));
        f.kind = "jellyfin".into();
        assert_eq!(for_new(&f).err(), Some("bad_kind"));
        let mut f = form();
        f.url = "http://two.example.net".into();
        assert_eq!(for_new(&f).err(), Some("bad_url"));
    }

    #[test]
    fn a_new_audiobookshelf_account() {
        let f = MusicAccountForm {
            kind: "audiobookshelf".into(),
            name: "books".into(),
            url: "https://abs.example.net".into(),
            method: "token".into(),
            token: Some("t".into()),
            ..Default::default()
        };
        let (l, a) = for_new(&f).unwrap();
        assert!(l.abs && l.token && !l.password);
        assert_eq!(a.kind, "audiobookshelf");
        assert_eq!(a.username, None);
        // ABS's own user and password: never the proxy's too.
        let f = MusicAccountForm {
            method: "password".into(),
            username: Some("me".into()),
            password: Some("pw".into()),
            proxy: true,
            ..f
        };
        let (l, a) = for_new(&f).unwrap();
        assert!(l.password && !l.token && l.user.is_none());
        assert_eq!(a.proxy_username, None);
        let mut p = answers(&f);
        assert_eq!(p("Server user: ", false).unwrap(), "me");
        assert_eq!(p("Proxy password for x: ", true).unwrap(), "");
    }

    #[test]
    fn answers_by_question() {
        let mut f = form();
        f.token = Some("tok".into());
        let mut p = answers(&f);
        assert_eq!(p("Server password for me: ", true).unwrap(), "pw");
        assert_eq!(p("Proxy (Authelia) user [me]: ", false).unwrap(), "");
        assert_eq!(p("Proxy password (empty: …): ", true).unwrap(), "");
        assert_eq!(p("Proxy password for me: ", true).unwrap(), "pw");
        assert_eq!(p("Audiobookshelf API token (…): ", true).unwrap(), "tok");
        assert!(p("Something else", false).is_err());
    }

    #[test]
    fn only_keyring_accounts_sign_in_again() {
        let c = spectra_music_core::config::parse_music_toml(
            "[[accounts]]\nname = \"a\"\nurl = \"https://a.example.net\"\nusername = \"u\"\npassword_file = \"/x\"\n",
        )
        .unwrap();
        assert_eq!(
            for_existing(&c.accounts[0], &form()).err(),
            Some("not_keyring")
        );
    }
}
