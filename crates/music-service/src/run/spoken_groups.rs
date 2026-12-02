//! `music_list` kinds for what books are grouped by:
//! `book_authors` (authors with description and image, books counted
//! that pass the filters), `book_series` (with `finished` of `books` and
//! the time), `book_collections` (`media` audiobook|podcast optional:
//! collections and playlists), `author` (`id`, or `author` = a name: the
//! author as `head`, its books, then the series they are in), `series`
//! (`id`, or `series` = a name: its books in order, each with its place)
//! and `collection` (`id`: books and episodes in order). From the store;
//! an author not stored is asked from the server.

use std::sync::Arc;

use spectra_music_core::model::{Audiobook, MusicItem, MusicListReq};

use super::spoken_lists::{SpokenJob, books, text};
use super::{Fail, Listing};
use crate::library::Library;
use crate::library::spoken::{book_track, episode_track};
use crate::source::{Audiobooks, Fleet, SourceError};

/// A group asked by id or by name.
#[derive(Clone, Debug)]
pub(super) enum By {
    Id(String),
    Name(String),
}

fn by(id: &Option<String>, name: &Option<String>) -> Result<By, &'static str> {
    match (text(id)?, text(name)?) {
        (Some(i), _) => Ok(By::Id(i)),
        (None, Some(n)) => Ok(By::Name(n)),
        (None, None) => Err("bad_request"),
    }
}

/// The group kinds, or `None` for others.
pub(super) fn job(req: &MusicListReq) -> Option<Result<SpokenJob, &'static str>> {
    Some(match req.kind.as_str() {
        "book_authors" => Ok(SpokenJob::Authors),
        "book_series" => Ok(SpokenJob::SeriesList),
        "book_collections" => match req.media.as_deref() {
            None | Some("") => Ok(SpokenJob::Collections(None)),
            Some(m @ ("audiobook" | "podcast")) => Ok(SpokenJob::Collections(Some(m.into()))),
            Some(_) => Err("bad_request"),
        },
        "author" => by(&req.id, &req.author).map(SpokenJob::Author),
        "series" => by(&req.id, &req.series).map(SpokenJob::Series),
        "collection" => {
            text(&req.id).and_then(|i| i.ok_or("bad_request").map(SpokenJob::Collection))
        }
        _ => return None,
    })
}

fn item(i: MusicItem) -> (MusicItem, Option<String>) {
    let c = match &i {
        MusicItem::Author(a) => a.cover.clone(),
        MusicItem::Series(s) => s.cover.clone(),
        MusicItem::Collection(c) => c.cover.clone(),
        MusicItem::Book(b) => b.cover.clone(),
        MusicItem::Episode(e) => e.cover.clone(),
        _ => None,
    };
    (i, c)
}

fn head(l: &mut Listing, title: &str, i: MusicItem) {
    l.title = Some(title.to_string());
    l.head = Some(item(i));
}

/// From the store; `None`: not stored (an author by id is asked from the
/// server, the others are not found).
pub(super) fn stored(j: &SpokenJob, lib: &Library, l: &mut Listing) -> Option<()> {
    match j {
        SpokenJob::Authors => {
            l.items = lib
                .book_authors()
                .into_iter()
                .map(MusicItem::Author)
                .map(item)
                .collect()
        }
        SpokenJob::SeriesList => {
            l.items = lib
                .book_series()
                .into_iter()
                .map(MusicItem::Series)
                .map(item)
                .collect()
        }
        SpokenJob::Collections(media) => {
            l.items = lib
                .book_collections(media.as_deref())
                .into_iter()
                .map(MusicItem::Collection)
                .map(item)
                .collect()
        }
        SpokenJob::Author(b) => {
            let r = match b {
                By::Id(id) => lib.author_detail(id),
                By::Name(n) => lib.author_named(n),
            };
            let (a, bs, series) = r?;
            head(l, &a.name.clone(), MusicItem::Author(a));
            books(l, bs);
            l.items
                .extend(series.into_iter().map(MusicItem::Series).map(item));
        }
        SpokenJob::Series(b) => {
            let r = match b {
                By::Id(id) => lib.series_detail(id),
                By::Name(n) => lib.series_named(n),
            };
            let (s, bs) = r?;
            head(l, &s.name.clone(), MusicItem::Series(s));
            books(l, bs);
        }
        SpokenJob::Collection(id) => {
            let (c, items) = lib.collection_detail(id)?;
            head(l, &c.name.clone(), MusicItem::Collection(c));
            for i in items {
                match &i {
                    MusicItem::Book(b) => l.tracks.push(book_track(b)),
                    MusicItem::Episode(e) => l.tracks.push(episode_track(e)),
                    _ => {}
                }
                l.items.push(item(i));
            }
        }
        _ => return None,
    }
    Some(())
}

/// From the server: an author by id (before the first sync, or not
/// stored); the lists only the store knows (empty before a sync), a
/// series or a collection it lacks is not found.
pub(super) async fn run(j: &SpokenJob, src: &Arc<Fleet>, l: &mut Listing) -> Result<(), Fail> {
    match j {
        SpokenJob::Author(By::Id(id)) => {
            let (a, bs): (_, Vec<Audiobook>) = src.author(id).await?;
            head(l, &a.name.clone(), MusicItem::Author(a));
            books(l, bs);
            Ok(())
        }
        SpokenJob::Authors | SpokenJob::SeriesList | SpokenJob::Collections(_) => Ok(()),
        _ => Err(Fail::Source(SourceError::NotFound)),
    }
}
