//! Audiobookshelf's JSON, as far as Spectra reads it (ABS 2.x REST API).
//! Every field defaults: a server that leaves one out still parses.

use serde::Deserialize;

#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct Libraries {
    pub libraries: Vec<Library>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Library {
    pub id: String,
    pub name: String,
    /// `book` or `podcast`.
    pub media_type: String,
}

/// A page of `/api/libraries/:id/items` (minified items).
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct Page {
    pub results: Vec<Item>,
    pub total: Option<u32>,
}

/// A library item: a book or a podcast.
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub library_id: String,
    pub media_type: String,
    pub media: Media,
    /// Unix ms.
    pub added_at: Option<u64>,
    /// Unix ms; moves when the item or its media changes (a new episode).
    pub updated_at: Option<u64>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Media {
    pub metadata: Metadata,
    pub cover_path: Option<String>,
    /// Seconds (books).
    pub duration: Option<f64>,
    pub chapters: Vec<Chapter>,
    /// Podcasts: the episodes (expanded items only).
    pub episodes: Vec<Episode>,
    pub num_episodes: Option<u32>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Metadata {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    /// Expanded items: a list; minified ones: `author_name`.
    pub authors: Vec<Named>,
    pub author_name: Option<String>,
    /// Podcasts.
    pub author: Option<String>,
    pub narrators: Vec<String>,
    pub narrator_name: Option<String>,
    pub series: Vec<Series>,
    pub series_name: Option<String>,
    pub description: Option<String>,
    pub description_plain: Option<String>,
    pub published_year: Option<String>,
    /// Books and podcasts (the explicit filter).
    pub explicit: bool,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct Named {
    pub name: String,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct Series {
    pub name: String,
    pub sequence: Option<String>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct Chapter {
    pub start: f64,
    pub end: f64,
    pub title: String,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Episode {
    pub id: String,
    pub library_item_id: String,
    pub title: String,
    pub description: Option<String>,
    pub episode: Option<String>,
    /// Unix ms.
    pub published_at: Option<u64>,
    pub duration: Option<f64>,
    pub audio_file: Option<AudioFile>,
    pub chapters: Vec<Chapter>,
    /// Not sent by ABS 2.x for episodes; read when a server does.
    pub explicit: bool,
    /// `recent-episodes` replies carry the show.
    pub podcast: Option<Box<Media>>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct AudioFile {
    pub duration: Option<f64>,
}

/// `/api/me`: the user and every item's progress.
#[derive(Deserialize, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Me {
    pub media_progress: Vec<Progress>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Progress {
    /// The progress record's own id (hide and delete take it).
    pub id: String,
    pub library_item_id: String,
    pub episode_id: Option<String>,
    pub duration: f64,
    pub current_time: f64,
    pub is_finished: bool,
    /// Unix ms.
    pub last_update: u64,
    pub hide_from_continue_listening: bool,
}

/// `recent-episodes`.
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct Recent {
    pub episodes: Vec<Episode>,
}

/// A playback session (`POST /api/items/:id/play[/:episodeId]`).
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub current_time: f64,
    pub duration: f64,
    pub chapters: Vec<Chapter>,
    pub audio_tracks: Vec<Track>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    pub start_offset: f64,
    pub duration: f64,
    pub content_url: String,
    /// 1-based (`/public/session/:id/track/:index`).
    pub index: Option<u32>,
}

/// `/login`, `/auth/openid/callback` and `/auth/refresh` (2.26+: an access
/// and a refresh token; before: `token`, which never expires).
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct LoginReply {
    pub user: LoginUser,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct LoginUser {
    pub token: Option<String>,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
}

impl std::fmt::Debug for LoginUser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LoginUser(<tokens hidden>)")
    }
}

impl LoginUser {
    /// The token for requests (the access token, else the old one) and
    /// the refresh token; empty strings count as none.
    pub fn tokens(self) -> Option<(String, Option<String>)> {
        let some = |s: Option<String>| s.filter(|t| !t.is_empty());
        let refresh = some(self.refresh_token);
        let access = some(self.access_token).or(some(self.token))?;
        Some((access, refresh))
    }
}

/// `/status` (no login needed): what the server is and how one logs in.
#[derive(Deserialize, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Status {
    pub app: String,
    pub server_version: Option<String>,
    pub auth_methods: Vec<String>,
}

/// `/api/libraries/:id/authors`.
#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct Authors {
    pub authors: Vec<Author>,
}

/// An author (`/api/authors/:id?include=items` adds the books).
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Author {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub image_path: Option<String>,
    pub library_id: String,
    pub num_books: Option<u32>,
    pub library_items: Vec<Item>,
}

/// A page of `/series`, `/collections` or `/playlists` of a library.
#[derive(Deserialize, Debug)]
#[serde(default)]
pub struct Results<T> {
    pub results: Vec<T>,
    pub total: Option<u32>,
}

impl<T> Default for Results<T> {
    fn default() -> Self {
        Self {
            results: Vec::new(),
            total: None,
        }
    }
}

/// A series or a collection: its books in order (minified items).
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct Shelf {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub books: Vec<Item>,
}

/// A user's playlist: books or episodes.
#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub items: Vec<PlaylistItem>,
}

#[derive(Deserialize, Debug, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct PlaylistItem {
    pub library_item_id: String,
    pub episode_id: Option<String>,
    pub library_item: Option<Item>,
}
