//! `Abs` audiobooks: every book library (hidden ones left out) walked in
//! pages (newest added first), a book with its chapters.

use spectra_music_core::model::{Audiobook, BookAuthor, BookCollection, BookSeries};
use spectra_rt::BoxFuture;

use super::{Abs, libraries::tag, map};
use crate::source::{Audiobooks, Res, SourceError};

impl Audiobooks for Abs {
    /// `size` books from `offset`, across the book libraries in order.
    fn books(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Audiobook>>> {
        Box::pin(async move {
            let size = size.max(1);
            let mut skip = offset;
            let mut out = Vec::new();
            for lib in self.libraries_of("book").await? {
                let first = skip / size;
                let mut page = first;
                let mut drop = (skip % size) as usize;
                loop {
                    let p = self.page(&lib.id, size, page).await?;
                    let total = p.total.unwrap_or(0);
                    if page == first && skip >= total && total > 0 {
                        // All of this library lies before `offset`.
                        skip -= total;
                        break;
                    }
                    let n = p.results.len();
                    out.extend(
                        p.results
                            .iter()
                            .filter(|i| i.media_type.is_empty() || i.media_type == "book")
                            .skip(drop)
                            .map(|i| {
                                let mut b = map::book(i);
                                (b.library, b.library_name) = tag(&lib);
                                b
                            }),
                    );
                    drop = 0;
                    if out.len() >= size as usize {
                        out.truncate(size as usize);
                        return Ok(out);
                    }
                    if (n as u32) < size {
                        skip = 0;
                        break;
                    }
                    page += 1;
                }
            }
            Ok(out)
        })
    }

    fn book<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Audiobook>> {
        Box::pin(async move {
            let i = self.item(id).await?;
            if !i.media_type.is_empty() && i.media_type != "book" {
                return Err(SourceError::NotFound);
            }
            let mut b = map::book(&i);
            b.library_name = self.library_name(&i.library_id).await?;
            Ok(b)
        })
    }

    fn authors(&self) -> BoxFuture<'_, Res<Vec<BookAuthor>>> {
        self.group_authors()
    }

    fn author<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(BookAuthor, Vec<Audiobook>)>> {
        self.group_author(id)
    }

    fn series(&self) -> BoxFuture<'_, Res<Vec<BookSeries>>> {
        self.group_series()
    }

    fn collections(&self) -> BoxFuture<'_, Res<Vec<BookCollection>>> {
        self.group_collections()
    }

    fn set_place<'a>(
        &'a self,
        book: &'a str,
        series: &'a str,
        place: &'a str,
    ) -> BoxFuture<'a, Res<()>> {
        Box::pin(self.put_place(book, series, place))
    }
}
