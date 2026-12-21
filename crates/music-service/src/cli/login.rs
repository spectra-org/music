//! `spectra-music login|logout`: the terminal, the keyring and one
//! `ping`; never the config (the lines to add are printed).

use spectra_servicekit::prompt::prompt;
use std::sync::Arc;

use spectra_secret::SecretStore;

use anyhow::{Context, bail};
use spectra_music_core::config::overlay::FILE;

mod keep;
use keep::{Kept, keep};
use spectra_music_core::paths;

use super::oauth;
use crate::login::abs::Browser;
use crate::login::abs::browser::{APP_REDIRECT, PASTE_REDIRECT, WAIT};
use crate::login::{self, Login};

fn keyring() -> Arc<dyn SecretStore> {
    Arc::new(spectra_secret::Keyring::session("Spectra music"))
}

/// `login`'s arguments.
#[derive(Debug, Default, PartialEq)]
pub struct Args {
    pub url: String,
    pub user: Option<String>,
    pub proxy: bool,
    pub name: String,
    pub abs: bool,
    /// Audiobookshelf: paste an API token instead of the browser login.
    pub token: bool,
    /// Audiobookshelf: `app`, `paste` or an address (default: `app` when
    /// the link handler is installed, else `paste`).
    pub redirect: Option<String>,
}

/// `login <url> [--kind k] [--user u] [--proxy basic] [--name n] [--token]
/// [--redirect r]`, or `login --callback <address>` (the link handler).
pub fn parse(mut it: std::vec::IntoIter<String>) -> anyhow::Result<super::Cmd> {
    let mut a = Args::default();
    let (mut url, mut name) = (None, None);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--callback" => return Ok(super::Cmd::LoginCallback(value(&mut it, "--callback")?)),
            "--user" => a.user = Some(value(&mut it, "--user")?),
            "--name" => name = Some(value(&mut it, "--name")?),
            "--token" => a.token = true,
            "--redirect" => a.redirect = Some(value(&mut it, "--redirect")?),
            "--kind" => match value(&mut it, "--kind")?.as_str() {
                "subsonic" => a.abs = false,
                "audiobookshelf" => a.abs = true,
                k => bail!("login: --kind takes subsonic or audiobookshelf, not {k}"),
            },
            "--proxy" => match value(&mut it, "--proxy")?.as_str() {
                "basic" => a.proxy = true,
                p => bail!("login: --proxy takes basic, not {p}"),
            },
            _ if url.is_none() && !arg.starts_with('-') => url = Some(arg),
            _ => bail!("login: unknown argument {arg}"),
        }
    }
    if (a.token || a.redirect.is_some()) && !a.abs {
        bail!("login: --token and --redirect are for --kind audiobookshelf");
    }
    a.url = url.context("login: the server address is missing")?;
    let default = if a.abs { "audiobookshelf" } else { "navidrome" };
    a.name = name.unwrap_or_else(|| default.into());
    Ok(super::Cmd::Login(a))
}

fn value(it: &mut std::vec::IntoIter<String>, flag: &str) -> anyhow::Result<String> {
    it.next().with_context(|| format!("{flag} needs a value"))
}

/// The redirect address `--redirect` names.
fn redirect(r: Option<&str>) -> String {
    match r {
        Some("app") => APP_REDIRECT.into(),
        Some("paste") => PASTE_REDIRECT.into(),
        Some(uri) => uri.into(),
        None if oauth::handler_installed(&|k| std::env::var_os(k)) => APP_REDIRECT.into(),
        None => PASTE_REDIRECT.into(),
    }
}

pub async fn login(a: Args) -> anyhow::Result<()> {
    let browser_login = a.abs && !a.token;
    let (tx, back) = spectra_rt::sync::mpsc::unbounded_channel();
    // The link handler hands the address back here; pasted lines too.
    let _listening = match (browser_login, paths::login_socket(&paths::env)) {
        (true, Some(p)) => Some(oauth::listen(&p, tx.clone()).await?),
        _ => None,
    };
    let mut open = oauth::open;
    let mut say = |s: &str| eprintln!("{s}");
    let browser = browser_login.then(|| Browser {
        open: &mut open,
        paste: Box::new(move || oauth::paste(tx)),
        back,
        redirect: redirect(a.redirect.as_deref()),
        wait: WAIT,
        say: &mut say,
    });
    let abs = a.abs;
    let done = login::login(
        Login {
            name: a.name,
            url: a.url,
            user: a.user,
            proxy: a.proxy,
            abs,
            token: a.token,
            password: false,
        },
        crate::system_transport(),
        crate::subsonic::random_salt(),
        &keyring(),
        &mut prompt,
        browser,
    )
    .await?;
    println!(
        "\nLogged in {} {}{}. Stored in your keyring as \"music/{}\".",
        if abs { "with" } else { "as" },
        done.user,
        done.server_version
            .as_ref()
            .map(|v| format!(" (server {v})"))
            .unwrap_or_default(),
        done.name,
    );
    let dir = paths::state_dir(&paths::env).context("no state dir (HOME is unset)")?;
    let declared =
        spectra_music_core::config::load(&spectra_music_core::config::source(&paths::env))
            .map(|c| c.accounts.iter().any(|a| a.name == done.name))
            .unwrap_or(false);
    match keep(&dir, &done.config, declared)? {
        Kept::Declared => println!("It is in your music.toml, which manages it."),
        Kept::Added => println!(
            "Added to the app's accounts ({}).",
            dir.join(FILE).display()
        ),
        Kept::There => println!("The app had it already; signed in again."),
    }
    Ok(())
}

/// `login --callback <address>`: what the `spectramusic://` handler runs.
/// The link handler: hands a sign-in address to the waiting login. An
/// `audiobookshelf://` link is also Audiobookshelf's phone app's: one that
/// is no sign-in, or comes while none waits, is ignored (never acted on).
pub async fn callback(address: &str) -> anyhow::Result<()> {
    if !oauth::takes(address) {
        eprintln!("spectra-music: not a sign-in address; ignored");
        return Ok(());
    }
    let path = paths::login_socket(&paths::env).context("XDG_RUNTIME_DIR is unset")?;
    match oauth::forward(&path, address).await {
        Err(_)
            if !address
                .trim()
                .to_ascii_lowercase()
                .starts_with("spectramusic://") =>
        {
            eprintln!("spectra-music: no sign-in is waiting; ignored");
            Ok(())
        }
        r => Ok(r?),
    }
}

pub async fn logout(name: &str) -> anyhow::Result<()> {
    if login::logout(&keyring(), name).await? {
        println!("Removed the passwords of \"{name}\" from the keyring.");
    } else {
        println!("No password for \"{name}\" in the keyring.");
    }
    Ok(())
}
