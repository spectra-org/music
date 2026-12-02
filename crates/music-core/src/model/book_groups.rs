//! What audiobooks are grouped by: authors (description,
//! image), series (books in order with their places) and collections (a
//! server's collections and playlists). Ids are provider-scoped like every
//! other item. Counts (`books`, `finished`, `duration`) are filled by the
//! store from the books that pass the filters (explicit, libraries).

use serde::{Deserialize, Serialize};

/// An author of books.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "author")]
pub struct BookAuthor {
    pub id: String,
    #[serde(default)]
    pub account: String,
    pub name: String,
    /// Plain text.
    #[serde(default)]
    pub description: Option<String>,
    /// The author's image (a cover id), when the server has one.
    #[serde(default)]
    pub cover: Option<String>,
    /// Books (that pass the filters).
    #[serde(default)]
    pub books: u32,
    /// Of them finished and in progress.
    #[serde(default)]
    pub finished: u32,
    #[serde(default)]
    pub in_progress: u32,
    #[serde(default)]
    pub library: Option<String>,
    #[serde(default)]
    pub library_name: Option<String>,
}

/// A book's place in a series.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesEntry {
    pub book: String,
    /// "1", "2.5"; none when the server has no place.
    pub sequence: Option<String>,
}

/// A series of books, in their order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "series")]
pub struct BookSeries {
    pub id: String,
    #[serde(default)]
    pub account: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// The first book's cover.
    #[serde(default)]
    pub cover: Option<String>,
    /// Books, and how many of them are finished ("3 of 7 finished").
    #[serde(default)]
    pub books: u32,
    #[serde(default)]
    pub finished: u32,
    /// In progress.
    #[serde(default)]
    pub in_progress: u32,
    /// Seconds, all books.
    #[serde(default)]
    pub duration: u32,
    /// The first three passing books' ids, for a stacked cover.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub front: Vec<String>,
    /// The books in order (kept in the store; left out of replies).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<SeriesEntry>,
    /// Its order was set by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
    #[serde(default)]
    pub library: Option<String>,
    #[serde(default)]
    pub library_name: Option<String>,
}

/// A collection of books, or a server playlist (books or episodes).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "collection")]
pub struct BookCollection {
    pub id: String,
    #[serde(default)]
    pub account: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// The first item's cover.
    #[serde(default)]
    pub cover: Option<String>,
    /// A playlist (the user's own; may hold episodes) rather than a
    /// collection (shared by the library).
    #[serde(default)]
    pub playlist: bool,
    /// `audiobook` or `podcast`: the library's kind.
    #[serde(default)]
    pub media: String,
    /// Items, finished ones, seconds.
    #[serde(default)]
    pub books: u32,
    #[serde(default)]
    pub finished: u32,
    /// In progress.
    #[serde(default)]
    pub in_progress: u32,
    #[serde(default)]
    pub duration: u32,
    /// The first three passing items' ids, for a stacked cover.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub front: Vec<String>,
    /// Book or episode ids in order (kept in the store; left out of replies).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<String>,
    #[serde(default)]
    pub library: Option<String>,
    #[serde(default)]
    pub library_name: Option<String>,
}
