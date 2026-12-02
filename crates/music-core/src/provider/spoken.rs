//! The podcast and audiobook parts of a provider, and progress sync.
//! Audiobookshelf implements them; fakes test the service's kind rules.

use super::{BoxFuture, Res};
use crate::model::{
    Audiobook, BookAuthor, BookCollection, BookSeries, MediaProgress, PodcastEpisode, PodcastShow,
};

/// A show from the listing with the server's change marker: an
/// unchanged marker means its episodes need not be fetched again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncShow {
    pub show: PodcastShow,
    pub changed: Option<String>,
}

/// `MediaKind::Podcast`.
pub trait Podcasts: Send + Sync {
    fn shows(&self) -> BoxFuture<'_, Res<Vec<PodcastShow>>>;
    /// Every show with its change marker (a sync). Default: no markers,
    /// so every show is fetched.
    fn library_shows(&self) -> BoxFuture<'_, Res<Vec<SyncShow>>> {
        Box::pin(async move {
            Ok(self
                .shows()
                .await?
                .into_iter()
                .map(|show| SyncShow {
                    show,
                    changed: None,
                })
                .collect())
        })
    }
    /// A show and its episodes, newest first.
    fn show<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(PodcastShow, Vec<PodcastEpisode>)>>;
    /// The newest episodes of every show.
    fn recent_episodes(&self, count: u32) -> BoxFuture<'_, Res<Vec<PodcastEpisode>>>;
}

/// `MediaKind::Audiobook`.
pub trait Audiobooks: Send + Sync {
    fn books(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Audiobook>>>;
    /// A book with its chapters and progress.
    fn book<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Audiobook>>;
    /// Every author (description, image; counts are the store's). Default: none.
    fn authors(&self) -> BoxFuture<'_, Res<Vec<BookAuthor>>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    /// An author and their books, from the server (an author not stored).
    fn author<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Res<(BookAuthor, Vec<Audiobook>)>> {
        Box::pin(async { Err(super::SourceError::Unsupported) })
    }
    /// Every series with its books in order. Default: none.
    fn series(&self) -> BoxFuture<'_, Res<Vec<BookSeries>>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    /// Collections and playlists with their items in order. Default: none.
    fn collections(&self) -> BoxFuture<'_, Res<Vec<BookCollection>>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    /// A book's place in a series, written to the server (an order set by
    /// hand, saved on request). Default: none.
    fn set_place<'a>(
        &'a self,
        _book: &'a str,
        _series: &'a str,
        _place: &'a str,
    ) -> BoxFuture<'a, Res<()>> {
        Box::pin(async { Err(super::SourceError::Unsupported) })
    }
}

/// `Feature::ProgressSync`: where a listener is in an episode or a book,
/// kept by the provider (the newest wins between devices).
pub trait Progress: Send + Sync {
    fn progress_of<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Option<MediaProgress>>>;
    fn report<'a>(&'a self, id: &'a str, p: &'a MediaProgress) -> BoxFuture<'a, Res<()>>;
    /// Playback of `id` ended here (another item, stop, the end): a
    /// playback session the adapter holds is closed. Default: a report.
    fn close<'a>(&'a self, id: &'a str, p: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        self.report(id, p)
    }
    /// `id` leaves "continue listening", its progress kept.
    /// Default: nothing on the provider (the store hides it here only).
    fn hide<'a>(&'a self, _id: &'a str) -> BoxFuture<'a, Res<()>> {
        Box::pin(async { Ok(()) })
    }
    /// `id` back to not started: its progress dropped.
    /// Default: position 0, not finished, reported.
    fn reset<'a>(&'a self, id: &'a str, now_ms: u64) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let p = MediaProgress {
                updated: now_ms,
                ..Default::default()
            };
            self.report(id, &p).await
        })
    }
    /// Every item's progress (for a sync), by item id. Default: none.
    fn all(&self) -> BoxFuture<'_, Res<Vec<(String, MediaProgress)>>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}
