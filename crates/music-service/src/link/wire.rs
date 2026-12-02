//! What travels on the link: queued tracks and the account (credentials
//! go only to the player, never to the log).

use super::*;

/// A queued track: what plays and its cover id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireTrack {
    pub track: MusicTrack,
    pub cover: Option<String>,
}

impl WireTrack {
    pub fn of(t: &crate::source::Track) -> Self {
        Self {
            track: t.item.clone(),
            cover: t.cover.clone(),
        }
    }

    pub fn into_track(self) -> crate::source::Track {
        Covered::new(self.track, self.cover)
    }
}

/// What the player needs to stream and scrobble: the server and resolved
/// secrets. Only ever sent over the socket (never argv or env); `Debug`
/// hides the secrets.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WireAccount {
    pub name: String,
    pub url: String,
    pub user: Option<String>,
    pub password: Option<String>,
    pub api_key: Option<String>,
    pub proxy_user: Option<String>,
    pub proxy_password: Option<String>,
    pub max_bit_rate: Option<u32>,
    /// The provider type: `audiobookshelf`; empty or
    /// `subsonic` (an older service) is Subsonic.
    pub kind: String,
    pub format: Option<String>,
    /// `[music] audio_rate` (0: follow each file). Missing from an older
    /// daemon: 0.
    pub audio_rate: u32,
    /// A browser login's token, shared with the library side in the
    /// same service; never sent over a socket.
    #[serde(skip)]
    pub tokens: crate::audiobookshelf::auth::Shared,
}

impl fmt::Debug for WireAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WireAccount({:?}, <secrets hidden>)", self.name)
    }
}

impl WireAccount {
    pub fn new(
        name: &str,
        url: &str,
        creds: &Creds,
        proxy: Option<&Basic>,
        max_bit_rate: Option<u32>,
        format: Option<String>,
    ) -> Self {
        let (user, password, api_key) = match creds {
            Creds::Token { user, password } => (Some(user.clone()), Some(password.clone()), None),
            Creds::ApiKey(k) => (None, None, Some(k.clone())),
        };
        Self {
            name: name.into(),
            url: url.into(),
            user,
            password,
            api_key,
            proxy_user: proxy.map(|p| p.user.clone()),
            proxy_password: proxy.map(|p| p.password.clone()),
            max_bit_rate,
            format,
            kind: String::new(),
            audio_rate: 0,
            tokens: Default::default(),
        }
    }

    pub fn creds(&self) -> Creds {
        match &self.api_key {
            Some(k) => Creds::ApiKey(k.clone()),
            None => Creds::Token {
                user: self.user.clone().unwrap_or_default(),
                password: self.password.clone().unwrap_or_default(),
            },
        }
    }

    pub fn proxy(&self) -> Option<Basic> {
        Some(Basic {
            user: self.proxy_user.clone()?,
            password: self.proxy_password.clone().unwrap_or_default(),
        })
    }
}
