//! `Abs` authors, series, collections and playlists:
//! asked per visible library (hidden ones never), series, collections and
//! playlists in pages. An author's image is its cover (`author-<id>`,
//! `/api/authors/:id/image`); a series' or collection's cover is its first
//! book's. A series' places come from each book's `seriesName` (ABS's
//! listing has no other); a playlist's items are books or episodes.

use spectra_music_core::model::{Audiobook, BookAuthor, BookCollection, BookSeries, SeriesEntry};
use spectra_rt::BoxFuture;

use super::{Abs, PAGE, libraries::tag, map, raw};
use crate::http::Method;
use crate::source::{Res, SourceError};
use crate::subsonic::encode;

/// An author's image as a cover id.
pub const AUTHOR_COVER: &str = "author-";

fn text(d: &Option<String>) -> Option<String> {
    Some(map::plain(d.as_deref()?)).filter(|d| !d.is_empty())
}

fn author(a: &raw::Author, lib: &raw::Library) -> BookAuthor {
    let (library, library_name) = tag(lib);
    BookAuthor {
        id: a.id.clone(),
        account: String::new(),
        name: a.name.clone(),
        description: text(&a.description),
        cover: a
            .image_path
            .as_ref()
            .filter(|p| !p.is_empty())
            .map(|_| format!("{AUTHOR_COVER}{}", a.id)),
        books: a.num_books.unwrap_or(a.library_items.len() as u32),
        library,
        library_name,
        ..Default::default()
    }
}

fn series(s: &raw::Shelf, lib: &raw::Library) -> BookSeries {
    let (library, library_name) = tag(lib);
    let entries = s
        .books
        .iter()
        .map(|b| SeriesEntry {
            book: b.id.clone(),
            sequence: map::place_in(
                b.media.metadata.series_name.as_deref().unwrap_or(""),
                &s.name,
            ),
        })
        .collect();
    BookSeries {
        id: s.id.clone(),
        account: String::new(),
        name: s.name.clone(),
        description: text(&s.description),
        cover: s.books.iter().find_map(map::cover),
        books: s.books.len() as u32,
        finished: 0,
        duration: s.books.iter().map(|b| map::secs(b.media.duration)).sum(),
        entries,
        library,
        library_name,
        ..Default::default()
    }
}

fn collection(s: &raw::Shelf, lib: &raw::Library) -> BookCollection {
    let (library, library_name) = tag(lib);
    BookCollection {
        id: s.id.clone(),
        account: String::new(),
        name: s.name.clone(),
        description: text(&s.description),
        cover: s.books.iter().find_map(map::cover),
        playlist: false,
        media: "audiobook".into(),
        books: s.books.len() as u32,
        finished: 0,
        duration: s.books.iter().map(|b| map::secs(b.media.duration)).sum(),
        entries: s.books.iter().map(|b| b.id.clone()).collect(),
        library,
        library_name,
        ..Default::default()
    }
}

fn playlist(p: &raw::Playlist, lib: &raw::Library) -> BookCollection {
    let (library, library_name) = tag(lib);
    let entries = p
        .items
        .iter()
        .map(
            |i| match i.episode_id.as_deref().filter(|e| !e.is_empty()) {
                Some(e) => map::episode_id(&i.library_item_id, e),
                None => i.library_item_id.clone(),
            },
        )
        .collect::<Vec<_>>();
    BookCollection {
        id: p.id.clone(),
        account: String::new(),
        name: p.name.clone(),
        description: text(&p.description),
        cover: p
            .items
            .iter()
            .find_map(|i| i.library_item.as_ref().and_then(map::cover)),
        playlist: true,
        media: if lib.media_type == "podcast" {
            "podcast"
        } else {
            "audiobook"
        }
        .into(),
        books: entries.len() as u32,
        finished: 0,
        duration: 0,
        entries,
        library,
        library_name,
        ..Default::default()
    }
}

impl Abs {
    /// Every page of `/api/libraries/:id/<what>`.
    async fn every<T: serde::de::DeserializeOwned>(&self, lib: &str, what: &str) -> Res<Vec<T>> {
        let mut out = Vec::new();
        for page in 0..10_000u32 {
            let r: raw::Results<T> = self
                .get(
                    &format!("/api/libraries/{}/{what}", encode(lib)),
                    &[
                        ("limit", PAGE.to_string()),
                        ("page", page.to_string()),
                        ("minified", "1".into()),
                    ],
                )
                .await?;
            let n = r.results.len() as u32;
            out.extend(r.results);
            if n < PAGE || r.total.is_some_and(|t| out.len() as u32 >= t) {
                break;
            }
        }
        Ok(out)
    }

    /// An author's image.
    pub(super) async fn author_image(&self, id: &str, size: u32) -> Res<Vec<u8>> {
        let r = self
            .send(
                Method::Get,
                &format!("/api/authors/{}/image", encode(id)),
                &[("width", size.to_string()), ("format", "jpeg".into())],
                None,
            )
            .await?;
        let image = r
            .content_type
            .as_deref()
            .is_some_and(|c| c.starts_with("image/"));
        if image && !r.body.is_empty() {
            Ok(r.body)
        } else {
            Err(SourceError::BadReply)
        }
    }

    pub(super) fn group_authors(&self) -> BoxFuture<'_, Res<Vec<BookAuthor>>> {
        Box::pin(async move {
            let mut out = Vec::new();
            for lib in self.libraries_of("book").await? {
                let r: raw::Authors = self
                    .get(&format!("/api/libraries/{}/authors", encode(&lib.id)), &[])
                    .await?;
                out.extend(r.authors.iter().map(|a| author(a, &lib)));
            }
            Ok(out)
        })
    }

    pub(super) fn group_author<'a>(
        &'a self,
        id: &'a str,
    ) -> BoxFuture<'a, Res<(BookAuthor, Vec<Audiobook>)>> {
        Box::pin(async move {
            let a: raw::Author = self
                .get(
                    &format!("/api/authors/{}", encode(id)),
                    &[("include", "items".into())],
                )
                .await?;
            let lib = self
                .libraries_of("book")
                .await?
                .into_iter()
                .find(|l| l.id == a.library_id)
                .ok_or(SourceError::NotFound)?;
            let books: Vec<Audiobook> = a
                .library_items
                .iter()
                .map(|i| {
                    let mut b = map::book(i);
                    (b.library, b.library_name) = tag(&lib);
                    b
                })
                .collect();
            let mut au = author(&a, &lib);
            au.books = books.len() as u32;
            Ok((au, books))
        })
    }

    pub(super) fn group_series(&self) -> BoxFuture<'_, Res<Vec<BookSeries>>> {
        Box::pin(async move {
            let mut out = Vec::new();
            for lib in self.libraries_of("book").await? {
                let v: Vec<raw::Shelf> = self.every(&lib.id, "series").await?;
                out.extend(v.iter().map(|s| series(s, &lib)));
            }
            Ok(out)
        })
    }

    pub(super) fn group_collections(&self) -> BoxFuture<'_, Res<Vec<BookCollection>>> {
        Box::pin(async move {
            let mut out = Vec::new();
            for lib in self.libraries_of("book").await? {
                let v: Vec<raw::Shelf> = self.every(&lib.id, "collections").await?;
                out.extend(v.iter().map(|s| collection(s, &lib)));
            }
            let mut libs = self.libraries_of("book").await?;
            libs.extend(self.libraries_of("podcast").await?);
            for lib in libs {
                let v: Vec<raw::Playlist> = self.every(&lib.id, "playlists").await?;
                out.extend(v.iter().map(|p| playlist(p, &lib)));
            }
            Ok(out)
        })
    }
}

#[cfg(test)]
mod tests;
