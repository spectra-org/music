//! `state.music.accounts` and the accounts manager's view of them:
//!server, sign-in, what is stored, the sync, the libraries, what
//! the app changed; `state.music.signin` while a sign-in waits.

use serde::{Deserialize, Serialize};

/// One account in `state.music.accounts`: who it is, whether it
/// answers, and what it can do (the app shows a feature only where some
/// account has it). Every configured or app-added account, also
/// those turned off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicAccountInfo {
    pub name: String,
    /// The provider type: `subsonic` or `audiobookshelf`.
    pub kind: String,
    /// `connecting`, `ok`, `offline`, `error` or `off` (turned off).
    pub status: String,
    /// A kind (never server text or a secret).
    pub error: Option<String>,
    /// The media kinds it serves: `music`, `podcast`, `audiobook`.
    pub media: Vec<String>,
    /// What it can do: `search`, `playlists`, `star`, `rate`, `scrobble`,
    /// `lyrics`, `similar`, `progress_sync`, `cover`, `genres`,
    /// `release_types`, `downloads`.
    pub features: Vec<String>,
    /// Its server's libraries, once known (Audiobookshelf), hidden ones
    /// included (marked).
    pub libraries: Vec<MusicLibraryRef>,
    // ---- the accounts manager ----
    /// The server's address (no user, no secret) and its host.
    pub url: String,
    pub host: String,
    /// `config` (music.toml) or `app` (added in the app).
    pub source: String,
    /// Turned on (default) or off in the app.
    pub enabled: bool,
    /// Automatic syncs on (default) or paused in the app.
    pub auto_sync: bool,
    /// How it signs in: `password`, `api_key`, `browser`, `token`.
    pub auth: String,
    /// A proxy in front takes a password too.
    pub proxy: bool,
    /// What the app changed: `enabled`, `auto_sync`, `library:<id>`.
    pub changed: Vec<String>,
    /// The `[[accounts]]` lines as it is now (Copy config; no secrets).
    pub config: String,
    // ---- the accounts kit's view (spectra_accounts::wire) ----
    /// The fields music.toml sets (read-only in the app, a lock).
    pub locked: Vec<String>,
    /// The file that manages it ("music.toml"); empty for the app's own.
    pub managed_by: String,
    /// `ok`, `needed` ("Sign in needed": no secret yet) or `expired`.
    pub login: String,
    /// The app keeps a copy (adopted from music.toml once).
    pub adopted: bool,
    /// What the store holds of it.
    pub counts: MusicAccountCounts,
    pub sync: MusicAccountSync,
}

/// What the store holds of one account.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicAccountCounts {
    pub albums: u32,
    pub artists: u32,
    pub tracks: u32,
    pub playlists: u32,
    pub books: u32,
    pub shows: u32,
    pub episodes: u32,
}

/// One account's sync.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicAccountSync {
    /// `idle`, `waiting` (wanted, its server not there yet), `syncing`,
    /// `offline` or `error` (the last one failed).
    pub status: String,
    /// While syncing: `catalog`, `albums`, `playlists`, `starred` (music),
    /// `items` (podcasts and audiobooks).
    pub phase: String,
    /// Of the phase: done so far and the total (0: not known).
    pub done: u32,
    pub total: u32,
    /// The last complete sync (unix ms) and how long it took.
    pub synced_at: Option<u64>,
    pub took_ms: Option<u64>,
    /// The failed sync's kind.
    pub error: Option<String>,
}

/// One library of an account's server: its id and name (the user's own
/// labels, shown in the app and `spectra-music libraries`), what it holds,
/// and whether the config hides it or keeps it apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicLibraryRef {
    pub id: String,
    pub name: String,
    /// `audiobook` or `podcast`.
    pub media: String,
    pub hidden: bool,
    pub separate: bool,
    /// The app set its mode; `hidden` and `separate` are with it.
    pub changed: bool,
}

/// A sign-in the service runs for the app: `state.music.signin`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicSignIn {
    /// The account (an added one: its new name).
    pub account: String,
    /// `checking`, `browser` (waiting for the browser login), `done` or
    /// `error`.
    pub step: String,
    /// With `browser`: the address the app opens.
    pub url: Option<String>,
    /// With `browser`: where the browser comes back (`spectramusic://oauth`,
    /// handed back by the link handler, or `http://localhost/spectra-music`,
    /// to paste).
    pub redirect: Option<String>,
    /// With `error`: a kind.
    pub error: Option<String>,
    /// With `done`/`checking`: what answered (server name and version).
    pub server: Option<String>,
}

/// A connection test: `state.music.check`. Nothing is saved by it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicAccountCheck {
    /// The form's name or the account tested.
    pub account: String,
    /// `checking` or `done`.
    pub step: String,
    /// It answered as the right kind of server, and the credentials given
    /// (if any) were taken.
    pub ok: bool,
    /// With `ok`: something to know (`unchecked`: no credentials given, so
    /// only the server was checked; `no_openid`: Audiobookshelf without
    /// OpenID Connect, use a token).
    pub warn: Option<String>,
    /// What answered: "Navidrome 0.55.2", "Audiobookshelf 2.17.5".
    pub server: Option<String>,
    pub open_subsonic: bool,
    /// Audiobookshelf offers the browser sign-in (OpenID Connect).
    pub openid: bool,
    /// Audiobookshelf takes a user and password (`local` in its
    /// `authMethods`).
    pub local: bool,
    /// The first answer's time.
    pub latency_ms: Option<u64>,
    /// Without `ok`: a kind (`tls`, `dns`, `connection`, `timeout`,
    /// `network`, `not_found`, `login_page`, `proxy_auth`, `auth`,
    /// `not_subsonic`, `not_abs`, `server`, `bad_url`).
    pub problem: Option<String>,
}

/// What the app sends to add an account or sign one in again:
/// `music` actions `account_add`, `account_login`. The secrets go to the
/// keyring (never to a file, a log or the state); its `Debug` leaves them
/// out.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicAccountForm {
    /// `subsonic` or `audiobookshelf`.
    pub kind: String,
    pub name: String,
    pub url: String,
    pub username: Option<String>,
    pub password: Option<String>,
    /// A proxy in front (HTTP Basic, e.g. Authelia).
    pub proxy: bool,
    /// The proxy's user (default: `username`) and password (default: the
    /// server's: `proxy_same`).
    pub proxy_username: Option<String>,
    pub proxy_password: Option<String>,
    /// Audiobookshelf: `browser` (default) or `token` (a pasted API token).
    pub method: String,
    pub token: Option<String>,
}

impl std::fmt::Debug for MusicAccountForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MusicAccountForm")
            .field("kind", &self.kind)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("proxy", &self.proxy)
            .field("method", &self.method)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_debug_leaves_the_secrets_out() {
        let f = MusicAccountForm {
            password: Some("hunter2".into()),
            proxy_password: Some("proxypw".into()),
            token: Some("tok3n".into()),
            username: Some("someone".into()),
            ..Default::default()
        };
        let d = format!("{f:?}");
        for s in ["hunter2", "proxypw", "tok3n", "someone"] {
            assert!(!d.contains(s), "{d}");
        }
    }
}
