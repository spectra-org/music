//! Requests and replies: `music_list` / `music_result`, `music` /
//! `music_done`, `music_cover`.

use serde::{Deserialize, Serialize};

use super::{MusicEntry, MusicItem, MusicLyrics};

/// `music_list` (client to server).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicListReq {
    pub req: String,
    pub kind: String,
    pub sort: Option<String>,
    pub offset: Option<u32>,
    pub size: Option<u32>,
    pub id: Option<String>,
    pub query: Option<String>,
    /// `albums`: only this genre's (a genre id is its name).
    pub genre: Option<String>,
    /// Only this account's items; absent: every account merged.
    /// `albums`, `artists`, `songs`, `playlists`, `genres`, `search`, `home`.
    pub account: Option<String>,
    /// `books`: only this author's, or this series' (in
    /// series order).
    pub author: Option<String>,
    pub series: Option<String>,
    /// `continue`: `audiobook` or `podcast`.
    pub media: Option<String>,
    /// Spoken kinds (`books`, `book_authors`, `book_series`, `shows`,
    /// `episodes`, `continue`): only this library's items (a library id,
    /// `state.music.accounts[].libraries`); absent: every library but the
    /// separate ones.
    pub library: Option<String>,
}

/// `music` (client to server): an action and its arguments.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicActionReq {
    /// With a `req`, a `music_done` answers.
    pub req: Option<String>,
    pub action: String,
    pub items: Vec<String>,
    pub start: Option<usize>,
    pub album: Option<String>,
    pub playlist: Option<String>,
    /// `play`: every album of this artist, in order.
    pub artist: Option<String>,
    pub shuffle: Option<bool>,
    pub position: Option<f64>,
    pub value: Option<f64>,
    pub on: Option<bool>,
    pub mode: Option<String>,
    pub index: Option<usize>,
    pub next: bool,
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub id: Option<String>,
    /// `star`: what `id` is: `track` (default), `album` or `artist`.
    pub kind: Option<String>,
    /// The accounts manager: which account, which library (an id),
    /// the add / sign-in form, the address the browser came back to.
    pub account: Option<String>,
    pub library: Option<String>,
    pub form: Option<Box<super::MusicAccountForm>>,
    pub address: Option<String>,
}

/// `music_result`: the answer to one `music_list`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicResult {
    pub req: String,
    pub ok: bool,
    pub error: Option<String>,
    pub kind: String,
    pub title: Option<String>,
    pub head: Option<MusicItem>,
    pub items: Vec<MusicEntry>,
    pub total: Option<u32>,
    pub more: bool,
    /// `queue`: the current entry.
    pub index: Option<usize>,
    /// `lyrics`: the track's lyrics, `None` for none (and every other kind).
    pub lyrics: Option<MusicLyrics>,
}

/// `music_done`: the answer to a `music` action that carried a `req`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicDone {
    pub req: String,
    pub ok: bool,
    pub error: Option<String>,
}

/// `music_cover`: a cover asked for in a reply is cached. `id`: the item
/// that showed `cover: null` (album, artist, playlist or track id);
/// `cover_id`: the server's cover id (items sharing a cover get one each).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicCover {
    pub id: String,
    pub cover_id: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MusicRequest {
    List(MusicListReq),
    Action(MusicActionReq),
}

#[derive(Clone, Debug, PartialEq, Eq)]
// Replies are moved once, through an Arc; boxing would only add noise.
#[allow(clippy::large_enum_variant)]
pub enum MusicReply {
    Result(MusicResult),
    Done(MusicDone),
}
