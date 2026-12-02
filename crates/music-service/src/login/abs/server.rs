//! Audiobookshelf's side of the browser login, as its phone app does
//! it ("mobile" OpenID flow, ABS server/auth/OidcAuthStrategy.js):
//! 1. `GET /auth/openid?response_type=code&redirect_uri=…&code_challenge=…
//!    &code_challenge_method=S256&state=…` answers a redirect to the login
//!    provider and a session cookie; ABS checks `redirect_uri` against its
//!    "Allowed Mobile Redirect URIs" (exact match, or the one entry `*`);
//! 2. the browser logs in; ABS's `/auth/openid/mobile-redirect` sends it to
//!    `redirect_uri?code=…&state=…`;
//! 3. `GET /auth/openid/callback?state=…&code=…&code_verifier=…` with the
//!    cookie answers the user with an access and a refresh token (2.26+),
//!    or before that a token that never expires.

use super::error::{OidcError, plain};
use super::pkce::{Pkce, param};
use crate::audiobookshelf::raw;
use crate::http::{Basic, Request, Response, Transport};
use crate::subsonic::encode;

/// Where ABS sends the browser.
pub struct Started {
    pub auth_url: String,
    /// `name=value; …` of ABS's cookies, for the callback.
    pub cookies: String,
}

/// What the login gives: the token for requests and, from ABS 2.26 on, the
/// refresh token.
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
}

async fn get(
    t: &Transport,
    url: String,
    basic: &Option<Basic>,
    cookies: Option<&str>,
) -> Result<Response, OidcError> {
    let mut req = Request::get(url, basic.clone());
    if let Some(c) = cookies {
        req.headers.push(("Cookie".into(), c.into()));
    }
    t(req).await.map_err(|_| OidcError::Net)
}

fn html(r: &Response) -> bool {
    r.content_type
        .as_deref()
        .is_some_and(|c| c.contains("html"))
}

/// A login page instead of ABS: the proxy's, refused or in the way.
fn proxy(basic: &Option<Basic>) -> OidcError {
    if basic.is_some() {
        OidcError::ProxyRefused
    } else {
        OidcError::ProxyInFront
    }
}

/// `/status`: ABS with OpenID Connect on; its version.
pub async fn status(
    t: &Transport,
    base: &str,
    basic: &Option<Basic>,
) -> Result<Option<String>, OidcError> {
    let r = get(t, format!("{base}/status"), basic, None).await?;
    match r.status {
        200 => {}
        300..=399 | 401 | 403 => return Err(proxy(basic)),
        _ => return Err(OidcError::NotAbs),
    }
    let s: raw::Status = match serde_json::from_slice(&r.body) {
        Ok(s) => s,
        Err(_) if html(&r) => return Err(proxy(basic)),
        Err(_) => return Err(OidcError::NotAbs),
    };
    if s.app != "audiobookshelf" {
        return Err(OidcError::NotAbs);
    }
    if !s.auth_methods.iter().any(|m| m == "openid") {
        return Err(OidcError::NoOpenId);
    }
    Ok(s.server_version)
}

/// Step 1: the provider's login address and ABS's session cookie.
pub async fn start(
    t: &Transport,
    base: &str,
    basic: &Option<Basic>,
    redirect: &str,
    pkce: &Pkce,
) -> Result<Started, OidcError> {
    let url = format!(
        "{base}/auth/openid?response_type=code&redirect_uri={}&code_challenge={}&code_challenge_method=S256&state={}",
        encode(redirect),
        encode(&pkce.challenge),
        encode(&pkce.state)
    );
    let r = get(t, url, basic, None).await?;
    let text = plain(&String::from_utf8_lossy(&r.body));
    match r.status {
        300..=399 => {}
        400 if text.contains("redirect_uri") => {
            return Err(OidcError::RedirectRejected(redirect.into()));
        }
        401 | 403 => return Err(proxy(basic)),
        404 => return Err(OidcError::NoOpenId),
        _ if html(&r) => return Err(proxy(basic)),
        _ => return Err(OidcError::Refused(text)),
    }
    let location = r.header("location").unwrap_or_default().to_string();
    // ABS passes our state on to the provider; a redirect without it is a
    // proxy's login page.
    if param(&location, "state").as_deref() != Some(pkce.state.as_str()) {
        return Err(proxy(basic));
    }
    let cookies: Vec<&str> = r
        .headers
        .iter()
        .filter(|(n, _)| n == "set-cookie")
        .filter_map(|(_, v)| v.split(';').next())
        .map(str::trim)
        .filter(|c| c.contains('='))
        .collect();
    if cookies.is_empty() {
        return Err(OidcError::BadReply);
    }
    Ok(Started {
        auth_url: location,
        cookies: cookies.join("; "),
    })
}

/// Step 3: the code and the verifier for the tokens.
pub async fn exchange(
    t: &Transport,
    base: &str,
    basic: &Option<Basic>,
    started: &Started,
    pkce: &Pkce,
    code: &str,
) -> Result<Tokens, OidcError> {
    let url = format!(
        "{base}/auth/openid/callback?state={}&code={}&code_verifier={}",
        encode(&pkce.state),
        encode(code),
        encode(&pkce.verifier)
    );
    let r = get(t, url, basic, Some(&started.cookies)).await?;
    let text = plain(&String::from_utf8_lossy(&r.body));
    match r.status {
        200 => {}
        // ABS sends errors of this flow to its web login page.
        300..=399 => {
            let to = r.header("location").unwrap_or_default();
            return Err(match param(to, "error") {
                Some(e) if e == "Unauthorized" => OidcError::NotAllowed,
                Some(e) => OidcError::Refused(plain(&e)),
                None => proxy(basic),
            });
        }
        400 if text.contains("No session") => return Err(OidcError::SessionLost),
        401 => return Err(OidcError::NotAllowed),
        403 => return Err(proxy(basic)),
        _ => return Err(OidcError::Refused(text)),
    }
    let reply: raw::LoginReply =
        serde_json::from_slice(&r.body).map_err(|_| OidcError::BadReply)?;
    let (access, refresh) = reply.user.tokens().ok_or(OidcError::BadReply)?;
    Ok(Tokens { access, refresh })
}
