//! `music_list` kinds for podcasts and audiobooks: `books`
//! (`sort` added|title|author|recent, `author`, `series`, `query`, paged),
//! `book` (`id`: its chapters and progress as `head`); authors, series and
//! collections in spoken_groups.rs; `shows`, `show`
//! (`id`: the show as `head`, its episodes newest first), `episodes` (the
//! newest across shows, paged), `continue` (`media` audiobook|podcast: in
//! progress, last listened first; podcasts then new episodes). From the
//! store once synced, else the server (books, a book, shows, a show,
//! episodes; a book's or show's answer is kept).

use std::sync::Arc;

use spectra_music_core::model::{
    Audiobook, MediaKind, MusicItem, MusicListReq, PodcastEpisode, PodcastShow,
};

use super::spoken_groups::{self, By};
use super::{Entry, Fail, Job, Listing, MAX_PAGE};
use crate::library::Library;
use crate::library::spoken::{BookQuery, book_track, episode_track};
use crate::source::{Audiobooks, Fleet, Podcasts, Progress};

const PAGE: u32 = 40;

#[derive(Clone)]
pub(super) enum SpokenJob {
    Books(BookQuery, u32, u32),
    Book(String),
    // In spoken_groups.rs:
    Authors,
    SeriesList,
    Collections(Option<String>),
    Author(By),
    Series(By),
    Collection(String),
    Shows,
    Show(String),
    Episodes(u32, u32),
    Continue(MediaKind, u32),
}

pub(super) fn text(v: &Option<String>) -> Result<Option<String>, &'static str> {
    match v.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(s) if s.len() <= 256 => Ok(Some(s.to_string())),
        Some(_) => Err("bad_request"),
    }
}

/// The spoken kinds, or `None` for others.
pub(super) fn job(req: &MusicListReq) -> Option<Result<Job, &'static str>> {
    let offset = req.offset.unwrap_or(0);
    let size = req.size.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let id = || text(&req.id).and_then(|i| i.ok_or("bad_request"));
    let j = match req.kind.as_str() {
        "books" => {
            if !matches!(
                req.sort.as_deref(),
                None | Some("added" | "title" | "author" | "recent")
            ) {
                return Some(Err("bad_request"));
            }
            let q = (|| {
                Ok(BookQuery {
                    sort: req.sort.clone(),
                    author: text(&req.author)?,
                    series: text(&req.series)?,
                    query: text(&req.query)?,
                })
            })();
            q.map(|q| SpokenJob::Books(q, offset, size))
        }
        "book" => id().map(SpokenJob::Book),
        "shows" => Ok(SpokenJob::Shows),
        "show" => id().map(SpokenJob::Show),
        "episodes" => Ok(SpokenJob::Episodes(offset, size)),
        "continue" => match req.media.as_deref().and_then(MediaKind::parse) {
            Some(k) if k != MediaKind::Music => Ok(SpokenJob::Continue(k, size)),
            _ => Err("bad_request"),
        },
        _ => return spoken_groups::job(req).map(|j| j.map(Job::Spoken)),
    };
    Some(j.map(Job::Spoken))
}

pub(super) fn books(l: &mut Listing, v: Vec<Audiobook>) {
    l.tracks.extend(v.iter().map(book_track));
    l.items.extend(
        v.into_iter()
            .map(|b| (b.cover.clone(), MusicItem::Book(b)))
            .map(|(c, i)| (i, c)),
    );
}

fn episodes(l: &mut Listing, v: Vec<PodcastEpisode>) {
    l.tracks.extend(v.iter().map(episode_track));
    l.items.extend(
        v.into_iter()
            .map(|e| (e.cover.clone(), MusicItem::Episode(e)))
            .map(|(c, i)| (i, c)),
    );
}

fn shows(v: Vec<PodcastShow>) -> Vec<Entry> {
    v.into_iter()
        .map(|s| (s.cover.clone(), MusicItem::Show(s)))
        .map(|(c, i)| (i, c))
        .collect()
}

fn book_head(l: &mut Listing, b: Audiobook) {
    l.title = Some(b.title.clone());
    l.tracks.push(book_track(&b));
    l.head = Some((MusicItem::Book(b.clone()), b.cover));
}

fn show_head(l: &mut Listing, s: PodcastShow, e: Vec<PodcastEpisode>) {
    l.title = Some(s.title.clone());
    l.head = Some((MusicItem::Show(s.clone()), s.cover));
    episodes(l, e);
}

/// From the store; `None`: not stored (a book without its chapters yet, a
/// show never seen).
pub(super) fn stored(j: &SpokenJob, lib: &Library, l: &mut Listing) -> Option<()> {
    match j {
        SpokenJob::Books(q, offset, size) => {
            let v = lib.books(q, *offset, *size);
            l.more = v.len() as u32 >= *size;
            books(l, v);
        }
        SpokenJob::Book(id) => {
            let b = lib.book(id).filter(|b| !b.chapters.is_empty())?;
            book_head(l, b);
        }
        SpokenJob::Shows => l.items = shows(lib.shows()),
        SpokenJob::Show(id) => {
            let (s, e) = lib.show(id)?;
            show_head(l, s, e);
        }
        SpokenJob::Episodes(offset, size) => {
            let v = lib.recent_episodes(*offset, *size);
            l.more = v.len() as u32 >= *size;
            episodes(l, v);
        }
        SpokenJob::Continue(MediaKind::Podcast, size) => episodes(l, lib.continue_episodes(*size)),
        SpokenJob::Continue(_, size) => books(l, lib.continue_books(*size)),
        g => spoken_groups::stored(g, lib, l)?,
    }
    Some(())
}

/// From the server (before the first sync, or an item not stored).
pub(super) async fn run(j: &SpokenJob, src: &Arc<Fleet>, l: &mut Listing) -> Result<(), Fail> {
    match j {
        SpokenJob::Books(_, offset, size) => {
            let v = src.books(*offset, *size).await?;
            l.more = v.len() as u32 >= *size;
            books(l, v);
        }
        SpokenJob::Book(id) => {
            let mut b = src.book(id).await?;
            b.progress = src.progress_of(id).await.ok().flatten();
            book_head(l, b);
        }
        SpokenJob::Shows => l.items = shows(src.shows().await?),
        SpokenJob::Show(id) => {
            let (s, e) = src.show(id).await?;
            show_head(l, s, e);
        }
        SpokenJob::Episodes(_, size) => episodes(l, src.recent_episodes(*size).await?),
        SpokenJob::Continue(..) => {}
        g => spoken_groups::run(g, src, l).await?,
    }
    Ok(())
}

/// A book's or show's answer from the server, kept for next time.
pub(super) fn keep(j: &SpokenJob, l: &Listing, lib: &mut Library) -> rusqlite::Result<()> {
    match (j, l.head.as_ref().map(|h| &h.0)) {
        (SpokenJob::Book(_), Some(MusicItem::Book(b))) => lib.keep_book(b),
        (SpokenJob::Show(_), Some(MusicItem::Show(s))) => {
            let e: Vec<PodcastEpisode> = l
                .items
                .iter()
                .filter_map(|(i, _)| match i {
                    MusicItem::Episode(e) => Some(e.clone()),
                    _ => None,
                })
                .collect();
            lib.keep_show(s, &e)
        }
        _ => Ok(()),
    }
}

/// A server answer for this is worth keeping.
pub(super) fn keeps(j: &SpokenJob) -> bool {
    matches!(j, SpokenJob::Book(_) | SpokenJob::Show(_))
}
