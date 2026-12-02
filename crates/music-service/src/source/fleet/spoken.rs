//! `Fleet`'s podcast, audiobook and progress parts: lists
//! merged across every account that serves the kind, one item's calls
//! routed to the account in front of its id; and a playback session opened
//! by the item's account.

use spectra_music_core::model::{
    Audiobook, BookAuthor, BookCollection, BookSeries, MediaProgress, PodcastEpisode, PodcastShow,
};

use super::Fleet;
use super::merge::{gather, interleave};
use crate::source::{
    Audiobooks, BoxFuture, Opened, Podcasts, Progress, Provider, Res, SourceError,
};

fn no<T>() -> Res<T> {
    Err(SourceError::Unsupported)
}

impl Podcasts for Fleet {
    fn shows(&self) -> BoxFuture<'_, Res<Vec<PodcastShow>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members.iter().filter(|m| m.podcasts().is_some()) {
                r.push(m.shows().await);
            }
            Ok(interleave(gather(r)?))
        })
    }

    fn show<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(PodcastShow, Vec<PodcastEpisode>)>> {
        Box::pin(async move {
            match self.route(id)?.podcasts() {
                Some(p) => p.show(id).await,
                None => no(),
            }
        })
    }

    fn recent_episodes(&self, count: u32) -> BoxFuture<'_, Res<Vec<PodcastEpisode>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members.iter().filter(|m| m.podcasts().is_some()) {
                r.push(m.recent_episodes(count).await);
            }
            let mut all: Vec<PodcastEpisode> = gather(r)?.into_iter().flatten().collect();
            all.sort_by_key(|e| std::cmp::Reverse(e.published));
            all.truncate(count as usize);
            Ok(all)
        })
    }
}

impl Audiobooks for Fleet {
    fn books(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Audiobook>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members.iter().filter(|m| m.audiobooks().is_some()) {
                r.push(m.books(offset, size).await);
            }
            Ok(interleave(gather(r)?))
        })
    }

    fn book<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Audiobook>> {
        Box::pin(async move {
            match self.route(id)?.audiobooks() {
                Some(b) => b.book(id).await,
                None => no(),
            }
        })
    }

    fn authors(&self) -> BoxFuture<'_, Res<Vec<BookAuthor>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members.iter().filter(|m| m.audiobooks().is_some()) {
                r.push(m.authors().await);
            }
            Ok(gather(r)?.into_iter().flatten().collect())
        })
    }

    fn author<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(BookAuthor, Vec<Audiobook>)>> {
        Box::pin(async move {
            match self.route(id)?.audiobooks() {
                Some(b) => b.author(id).await,
                None => no(),
            }
        })
    }

    fn series(&self) -> BoxFuture<'_, Res<Vec<BookSeries>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members.iter().filter(|m| m.audiobooks().is_some()) {
                r.push(m.series().await);
            }
            Ok(gather(r)?.into_iter().flatten().collect())
        })
    }

    fn collections(&self) -> BoxFuture<'_, Res<Vec<BookCollection>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members.iter().filter(|m| m.audiobooks().is_some()) {
                r.push(m.collections().await);
            }
            Ok(gather(r)?.into_iter().flatten().collect())
        })
    }

    fn set_place<'a>(
        &'a self,
        book: &'a str,
        series: &'a str,
        place: &'a str,
    ) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.route(book)?.audiobooks() {
                Some(b) => b.set_place(book, series, place).await,
                None => no(),
            }
        })
    }
}

impl Progress for Fleet {
    fn progress_of<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Option<MediaProgress>>> {
        Box::pin(async move {
            match self.route(id)?.progress() {
                Some(p) => p.progress_of(id).await,
                None => no(),
            }
        })
    }

    fn report<'a>(&'a self, id: &'a str, pr: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.route(id)?.progress() {
                Some(p) => p.report(id, pr).await,
                None => no(),
            }
        })
    }

    fn close<'a>(&'a self, id: &'a str, pr: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.route(id)?.progress() {
                Some(p) => p.close(id, pr).await,
                None => no(),
            }
        })
    }

    fn hide<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.route(id)?.progress() {
                Some(p) => p.hide(id).await,
                None => no(),
            }
        })
    }

    fn reset<'a>(&'a self, id: &'a str, now_ms: u64) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            match self.route(id)?.progress() {
                Some(p) => p.reset(id, now_ms).await,
                None => no(),
            }
        })
    }

    fn all(&self) -> BoxFuture<'_, Res<Vec<(String, MediaProgress)>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.members.iter().filter(|m| m.progress().is_some()) {
                r.push(m.all().await);
            }
            Ok(gather(r)?.into_iter().flatten().collect())
        })
    }
}

impl Fleet {
    /// A playback session for `id` from its account (`None`: plain stream).
    pub async fn open(&self, id: &str) -> Res<Option<Opened>> {
        match self.route(id)?.streams() {
            Some(s) => s.open(id).await,
            None => Ok(None),
        }
    }
}
