//! `Scoped`'s podcast, audiobook (with authors, series, collections) and progress parts.

use spectra_music_core::model::{
    Audiobook, BookAuthor, BookCollection, BookSeries, MediaProgress, PodcastEpisode, PodcastShow,
};

use super::Scoped;
use crate::source::{Audiobooks, BoxFuture, Podcasts, Progress, Res, SourceError, SyncShow};

impl Podcasts for Scoped {
    fn shows(&self) -> BoxFuture<'_, Res<Vec<PodcastShow>>> {
        Box::pin(async move {
            let p = self.inner.podcasts().ok_or(SourceError::Unsupported)?;
            Ok(p.shows()
                .await?
                .into_iter()
                .map(|s| self.o_show(s))
                .collect())
        })
    }

    fn library_shows(&self) -> BoxFuture<'_, Res<Vec<SyncShow>>> {
        Box::pin(async move {
            let p = self.inner.podcasts().ok_or(SourceError::Unsupported)?;
            Ok(p.library_shows()
                .await?
                .into_iter()
                .map(|s| SyncShow {
                    show: self.o_show(s.show),
                    changed: s.changed,
                })
                .collect())
        })
    }

    fn show<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(PodcastShow, Vec<PodcastEpisode>)>> {
        Box::pin(async move {
            let p = self.inner.podcasts().ok_or(SourceError::Unsupported)?;
            let (s, e) = p.show(self.inn(id)).await?;
            Ok((
                self.o_show(s),
                e.into_iter().map(|e| self.o_episode(e)).collect(),
            ))
        })
    }

    fn recent_episodes(&self, count: u32) -> BoxFuture<'_, Res<Vec<PodcastEpisode>>> {
        Box::pin(async move {
            let p = self.inner.podcasts().ok_or(SourceError::Unsupported)?;
            let e = p.recent_episodes(count).await?;
            Ok(e.into_iter().map(|e| self.o_episode(e)).collect())
        })
    }
}

impl Audiobooks for Scoped {
    fn books(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Audiobook>>> {
        Box::pin(async move {
            let b = self.inner.audiobooks().ok_or(SourceError::Unsupported)?;
            let l = b.books(offset, size).await?;
            Ok(l.into_iter().map(|b| self.o_book(b)).collect())
        })
    }

    fn book<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Audiobook>> {
        Box::pin(async move {
            let b = self.inner.audiobooks().ok_or(SourceError::Unsupported)?;
            Ok(self.o_book(b.book(self.inn(id)).await?))
        })
    }

    fn authors(&self) -> BoxFuture<'_, Res<Vec<BookAuthor>>> {
        Box::pin(async move {
            let b = self.inner.audiobooks().ok_or(SourceError::Unsupported)?;
            let v = b.authors().await?;
            Ok(v.into_iter().map(|a| self.o_author(a)).collect())
        })
    }

    fn author<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(BookAuthor, Vec<Audiobook>)>> {
        Box::pin(async move {
            let b = self.inner.audiobooks().ok_or(SourceError::Unsupported)?;
            let (a, books) = b.author(self.inn(id)).await?;
            Ok((
                self.o_author(a),
                books.into_iter().map(|b| self.o_book(b)).collect(),
            ))
        })
    }

    fn series(&self) -> BoxFuture<'_, Res<Vec<BookSeries>>> {
        Box::pin(async move {
            let b = self.inner.audiobooks().ok_or(SourceError::Unsupported)?;
            let v = b.series().await?;
            Ok(v.into_iter().map(|s| self.o_series(s)).collect())
        })
    }

    fn collections(&self) -> BoxFuture<'_, Res<Vec<BookCollection>>> {
        Box::pin(async move {
            let b = self.inner.audiobooks().ok_or(SourceError::Unsupported)?;
            let v = b.collections().await?;
            Ok(v.into_iter().map(|c| self.o_collection(c)).collect())
        })
    }

    fn set_place<'a>(
        &'a self,
        book: &'a str,
        series: &'a str,
        place: &'a str,
    ) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let b = self.inner.audiobooks().ok_or(SourceError::Unsupported)?;
            b.set_place(self.inn(book), series, place).await
        })
    }
}

impl Scoped {
    fn o_author(&self, mut a: BookAuthor) -> BookAuthor {
        a.id = self.out(&a.id);
        a.cover = a.cover.map(|c| self.out(&c));
        a.account = self.account().to_string();
        a
    }

    fn o_series(&self, mut s: BookSeries) -> BookSeries {
        s.id = self.out(&s.id);
        s.cover = s.cover.map(|c| self.out(&c));
        s.account = self.account().to_string();
        for e in &mut s.entries {
            e.book = self.out(&e.book);
        }
        s
    }

    fn o_collection(&self, mut c: BookCollection) -> BookCollection {
        c.id = self.out(&c.id);
        c.cover = c.cover.map(|x| self.out(&x));
        c.account = self.account().to_string();
        c.entries = c.entries.iter().map(|e| self.out(e)).collect();
        c
    }
}

impl Progress for Scoped {
    fn progress_of<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Option<MediaProgress>>> {
        Box::pin(async move {
            let p = self.inner.progress().ok_or(SourceError::Unsupported)?;
            p.progress_of(self.inn(id)).await
        })
    }

    fn report<'a>(&'a self, id: &'a str, pr: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let p = self.inner.progress().ok_or(SourceError::Unsupported)?;
            p.report(self.inn(id), pr).await
        })
    }

    fn close<'a>(&'a self, id: &'a str, pr: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let p = self.inner.progress().ok_or(SourceError::Unsupported)?;
            p.close(self.inn(id), pr).await
        })
    }

    fn hide<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let p = self.inner.progress().ok_or(SourceError::Unsupported)?;
            p.hide(self.inn(id)).await
        })
    }

    fn reset<'a>(&'a self, id: &'a str, now_ms: u64) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            let p = self.inner.progress().ok_or(SourceError::Unsupported)?;
            p.reset(self.inn(id), now_ms).await
        })
    }

    fn all(&self) -> BoxFuture<'_, Res<Vec<(String, MediaProgress)>>> {
        Box::pin(async move {
            let p = self.inner.progress().ok_or(SourceError::Unsupported)?;
            let l = p.all().await?;
            Ok(l.into_iter().map(|(id, pr)| (self.out(&id), pr)).collect())
        })
    }
}
