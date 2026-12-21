//! The browser login to Audiobookshelf: ABS checked, the provider's
//! login opened in the browser, the code waited for (from the
//! `spectramusic://` link handler or pasted), then swapped for the tokens.
//!
//! The redirect address: ABS only allows `scheme://host/path` there (no
//! port: its settings check is `^\w+://[\w\.-]+(/[\w\./-]*)*$`), so a
//! loopback listener on a free port can't be allowed. Hence a link scheme
//! (the package's handler hands the address back) or, without a handler,
//! `http://localhost/spectra-music`: nothing listens on port 80, the
//! browser shows that it can't connect, and the address with the code is
//! pasted here. The code is useless without ABS's cookie and the PKCE
//! verifier, which never leave this process.
//!
//! A server that refuses `spectramusic://oauth` (a default ABS allows only
//! its phone app's `audiobookshelf://oauth`) is asked again with that one;
//! the package's handler takes both, and only an address with this
//! attempt's state is ever used.

use std::time::Duration;

use spectra_rt::sync::mpsc::UnboundedReceiver;

use super::error::{OidcError, plain};
use super::pkce::{Pkce, param};
use super::server::{self, Tokens};
use crate::http::{Basic, Transport};

/// Handed back by the package's link handler (`spectra-music login
/// --callback`).
pub const APP_REDIRECT: &str = "spectramusic://oauth";
/// Audiobookshelf's default allowed address (its phone app's): tried when
/// a server refuses ours. The package's handler takes it too.
pub const ABS_REDIRECT: &str = "audiobookshelf://oauth";
/// Pasted by hand: no handler needed.
pub const PASTE_REDIRECT: &str = "http://localhost/spectra-music";

/// How long the login may take.
pub const WAIT: Duration = Duration::from_secs(5 * 60);

pub struct Browser<'a> {
    /// Opens an address in the browser (`xdg-open`; tests: a fake).
    pub open: &'a mut dyn FnMut(&str) -> std::io::Result<()>,
    /// Starts taking pasted lines (after the prompts, which read stdin too).
    pub paste: Box<dyn FnOnce() + 'a>,
    /// Addresses coming back: from the link handler and pasted lines.
    pub back: UnboundedReceiver<String>,
    /// `APP_REDIRECT`, `PASTE_REDIRECT` or `--redirect`.
    pub redirect: String,
    pub wait: Duration,
    /// Tells the user (stderr).
    pub say: &'a mut dyn FnMut(&str),
}

pub struct Got {
    pub tokens: Tokens,
    pub version: Option<String>,
}

pub async fn login(
    base: &str,
    basic: &Option<Basic>,
    t: &Transport,
    b: Browser<'_>,
) -> Result<Got, OidcError> {
    let Browser {
        open,
        paste,
        mut back,
        mut redirect,
        wait,
        say,
    } = b;
    let version = server::status(t, base, basic).await?;
    let pkce = Pkce::new();
    let started = match server::start(t, base, basic, &redirect, &pkce).await {
        // A default ABS allows only its own app's address: the package's
        // link handler takes that one too (only our state is ever used).
        Err(OidcError::RedirectRejected(_)) if redirect == APP_REDIRECT => {
            match server::start(t, base, basic, ABS_REDIRECT, &pkce).await {
                Ok(s) => {
                    redirect = ABS_REDIRECT.into();
                    s
                }
                // Neither allowed: ours is the one to add.
                Err(OidcError::RedirectRejected(_)) => {
                    return Err(OidcError::RedirectRejected(APP_REDIRECT.into()));
                }
                Err(e) => return Err(e),
            }
        }
        r => r?,
    };
    say(&format!(
        "Log in to Audiobookshelf in the browser (opening it now; else open this):\n{}\n",
        started.auth_url
    ));
    if open(&started.auth_url).is_err() {
        say("Could not start the browser; open the address above yourself.");
    }
    say(&if redirect.starts_with("http") {
        format!(
            "Afterwards the browser can't reach {redirect}: copy that whole address \
             (with ?code=) from the address bar and paste it here."
        )
    } else {
        format!(
            "Afterwards let the browser open the {} link; the login comes back here by itself. \
             If nothing happens, paste the address it tried to open here.",
            redirect.split("://").next().unwrap_or_default()
        )
    });
    paste();
    let minutes = wait.as_secs().div_ceil(60);
    let code = spectra_rt::time::timeout(wait, code_from(&mut back, &pkce.state, say))
        .await
        .map_err(|_| OidcError::TimedOut(minutes))??;
    let tokens = server::exchange(t, base, basic, &started, &pkce, &code).await?;
    Ok(Got { tokens, version })
}

/// The code of the address that carries this attempt's state; others are
/// ignored (said so).
async fn code_from(
    back: &mut UnboundedReceiver<String>,
    state: &str,
    say: &mut dyn FnMut(&str),
) -> Result<String, OidcError> {
    while let Some(u) = back.recv().await {
        let u = u.trim();
        if u.is_empty() {
            continue;
        }
        let ours = param(u, "state").as_deref() == Some(state);
        match (param(u, "code"), param(u, "error")) {
            (_, Some(e)) if ours => return Err(OidcError::Denied(plain(&e))),
            // ABS's mobile-redirect writes a missing code as "undefined".
            (Some(c), _) if ours && !c.is_empty() && c != "undefined" => return Ok(c),
            (Some(_), _) if ours => return Err(OidcError::Denied("no code came back".into())),
            (Some(_), _) | (_, Some(_)) => {
                say("That address belongs to another login attempt; ignored. Still waiting.")
            }
            _ => {
                say("That address has no ?code=…&state=…; paste the whole address. Still waiting.")
            }
        }
    }
    Err(OidcError::Denied("the login was cancelled".into()))
}
