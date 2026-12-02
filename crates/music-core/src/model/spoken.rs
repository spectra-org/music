//! Podcast and audiobook items (served by the Audiobookshelf adapter).
//! Ids are provider-scoped (`<account>:<id>`) like every other item.

use serde::{Deserialize, Serialize};

/// Where a listener is in an episode or a book, as the provider keeps it.
/// Positions and durations in seconds; `updated` unix ms (the newest wins
/// when two devices disagree).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaProgress {
    pub position: f64,
    pub duration: f64,
    pub finished: bool,
    pub updated: u64,
    /// Removed from "continue listening" (ABS
    /// `hideFromContinueListening`): the progress stays.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

// Positions are never NaN (the engine and the adapters clamp them); Eq lets
// replies holding progress stay `Eq`.
impl Eq for MediaProgress {}

impl MediaProgress {
    /// 0.0-1.0; finished counts as 1.
    pub fn fraction(&self) -> f64 {
        if self.finished {
            1.0
        } else if self.duration > 0.0 {
            (self.position / self.duration).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Started and not finished ("continue listening").
    pub fn in_progress(&self) -> bool {
        !self.finished && self.position > 0.0
    }
}

/// A podcast.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "show")]
pub struct PodcastShow {
    pub id: String,
    pub account: String,
    pub title: String,
    pub author: Option<String>,
    pub description: Option<String>,
    pub episodes: u32,
    pub cover: Option<String>,
    /// Episodes not started yet (filled from the store).
    #[serde(default)]
    pub new_episodes: u32,
    /// The newest episode's date, unix ms (filled from the store).
    #[serde(default)]
    pub latest: Option<u64>,
    /// Added to the server, unix ms.
    #[serde(default)]
    pub added: Option<u64>,
    /// The server library it is in (its id and name; `music_list`
    /// `library` filters by the id).
    #[serde(default)]
    pub library: Option<String>,
    #[serde(default)]
    pub library_name: Option<String>,
    /// The server marks it explicit (an episode: itself or its show).
    #[serde(default)]
    pub explicit: bool,
    /// Its episodes' order, `oldest` or `newest` first (set
    /// on a `show` reply, the list comes in it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
}

/// A podcast episode; `progress` `None` = never started (new).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "episode")]
pub struct PodcastEpisode {
    pub id: String,
    pub account: String,
    pub show_id: String,
    pub show: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    /// The episode number, as the feed has it.
    #[serde(default)]
    pub episode: Option<String>,
    /// Unix ms.
    pub published: Option<u64>,
    /// Seconds.
    pub duration: u32,
    pub cover: Option<String>,
    pub progress: Option<MediaProgress>,
    /// The server library (as the show's).
    #[serde(default)]
    pub library: Option<String>,
    #[serde(default)]
    pub library_name: Option<String>,
    /// The server marks it explicit (an episode: itself or its show).
    #[serde(default)]
    pub explicit: bool,
}

impl PodcastEpisode {
    /// `new`, `in_progress` or `played`.
    pub fn state(&self) -> &'static str {
        match &self.progress {
            Some(p) if p.finished => "played",
            Some(p) if p.in_progress() => "in_progress",
            _ => "new",
        }
    }
}

/// A chapter of a book (or an episode): seconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaChapter {
    pub title: String,
    pub start: f64,
    pub end: f64,
}

impl Eq for MediaChapter {}

/// An audiobook.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "book")]
pub struct Audiobook {
    pub id: String,
    pub account: String,
    pub title: String,
    pub authors: Vec<String>,
    pub narrators: Vec<String>,
    /// The series and this book's place in it ("1", "2.5").
    pub series: Option<String>,
    pub series_pos: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    /// Added to the server, unix ms.
    #[serde(default)]
    pub added: Option<u64>,
    /// Seconds.
    pub duration: u32,
    pub cover: Option<String>,
    pub chapters: Vec<MediaChapter>,
    pub progress: Option<MediaProgress>,
    /// The server library it is in.
    #[serde(default)]
    pub library: Option<String>,
    #[serde(default)]
    pub library_name: Option<String>,
    /// The server marks it explicit (an episode: itself or its show).
    #[serde(default)]
    pub explicit: bool,
}

impl Audiobook {
    /// The chapter at `pos` seconds (its index).
    pub fn chapter_at(&self, pos: f64) -> Option<usize> {
        self.chapters
            .iter()
            .position(|c| pos >= c.start && pos < c.end)
    }
}
