//! Why a provider request failed: kinds only, never server text.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceError {
    /// The server refused the credentials (Subsonic 40-44, 50).
    Auth,
    /// A proxy in front refused: 401/403 or a redirect that is not a
    /// Subsonic reply (Authelia).
    ProxyAuth,
    NotFound,
    /// The server answered with an error (5xx, other Subsonic codes).
    Server,
    /// Not a reply of the expected kind.
    BadReply,
    Timeout,
    Network,
    /// The provider has no such capability, or no account owns the id.
    Unsupported,
}

impl SourceError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Auth => "auth",
            Self::ProxyAuth => "proxy_auth",
            Self::NotFound => "not_found",
            Self::Server => "server",
            Self::BadReply => "bad_reply",
            Self::Timeout => "timeout",
            Self::Network => "network",
            Self::Unsupported => "unsupported",
        }
    }

    /// The server could not be reached (status `offline`).
    pub fn offline(&self) -> bool {
        matches!(self, Self::Timeout | Self::Network)
    }
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

pub type Res<T> = Result<T, SourceError>;
