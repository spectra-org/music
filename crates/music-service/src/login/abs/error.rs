//! Why the browser login failed, in words that say what to do.
//! Server text is shown only cut to plain ASCII.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OidcError {
    /// Nothing answered.
    Net,
    /// `/status` was not Audiobookshelf's.
    NotAbs,
    /// A login page (a forward-auth proxy) answered instead of ABS.
    ProxyInFront,
    /// With `--proxy basic`: the proxy still refused.
    ProxyRefused,
    /// OpenID Connect is not on in ABS.
    NoOpenId,
    /// ABS does not allow this redirect address.
    RedirectRejected(String),
    /// ABS said no, with its words.
    Refused(String),
    /// ABS refused the account after the provider's login.
    NotAllowed,
    /// ABS refused its own user and password.
    WrongPassword,
    /// ABS no longer knew the login (its session cookie).
    SessionLost,
    /// The provider sent an error back (`error=`).
    Denied(String),
    /// Nothing came back in time (minutes).
    TimedOut(u64),
    /// An answer ABS would not give.
    BadReply,
}

/// Printable ASCII, at most 120 characters.
pub fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(120)
        .collect::<String>()
        .trim()
        .to_string()
}

impl fmt::Display for OidcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Net => f.write_str("the server could not be reached"),
            Self::NotAbs => f.write_str("no Audiobookshelf at that address (its /status did not answer)"),
            Self::ProxyInFront => f.write_str(
                "a login page answered instead of Audiobookshelf (a proxy like Authelia in front?): \
                 add --proxy basic --user <proxy user>, or let /status, /auth/ and /api/ through the proxy",
            ),
            Self::ProxyRefused => f.write_str("the proxy in front (Authelia) refused the proxy user or password"),
            Self::NoOpenId => f.write_str(
                "OpenID Connect is not enabled in this Audiobookshelf; log in with an API token instead: add --token",
            ),
            Self::RedirectRejected(uri) => write!(
                f,
                "Audiobookshelf does not allow the address {uri}.\n\
                 Add it in Audiobookshelf: Settings > Authentication > OpenID Connect > \
                 Allowed Mobile Redirect URIs (keep audiobookshelf://oauth for the phone app), save, and run this again"
            ),
            Self::Refused(why) => write!(f, "Audiobookshelf refused the login: {why}"),
            Self::NotAllowed => f.write_str(
                "Audiobookshelf refused the account after the login (no such user there with auto-register off, \
                 an inactive user, or a missing group claim)",
            ),
            Self::WrongPassword => f.write_str("Audiobookshelf refused the user or password"),
            Self::SessionLost => f.write_str("Audiobookshelf no longer knew this login; run it again"),
            Self::Denied(why) => write!(f, "the login was refused: {why}"),
            Self::TimedOut(m) => write!(f, "no login came back within {m} minutes"),
            Self::BadReply => f.write_str("the answer was not what Audiobookshelf sends"),
        }
    }
}
