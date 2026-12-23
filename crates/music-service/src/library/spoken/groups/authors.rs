//! Authors of audiobooks, in view and by name.

use super::*;

impl Library {
    /// Every author in view with its passing books' count; none left: out.
    pub fn book_authors(&self) -> Vec<BookAuthor> {
        let books = self.all_books();
        let mut out: Vec<BookAuthor> = self
            .group_rows::<BookAuthor>("book_authors")
            .into_iter()
            .filter(|a| {
                self.in_view(
                    &a.account,
                    a.library.as_deref(),
                    a.library_name.as_deref(),
                    false,
                )
            })
            .filter_map(|mut a| {
                let mine = self.author_books(&a, &books);
                a.books = mine.len() as u32;
                (a.finished, a.in_progress) = tally(&mine);
                (a.books > 0).then_some(a)
            })
            .collect();
        let have = self.accounts_with("book_authors");
        let mut names: BTreeMap<String, BookAuthor> = BTreeMap::new();
        for b in books.iter().filter(|b| !have.contains(&b.account)) {
            for n in &b.authors {
                let e = names.entry(n.clone()).or_insert_with(|| BookAuthor {
                    name: n.clone(),
                    ..Default::default()
                });
                e.books += 1;
                e.finished += finished(&b.progress) as u32;
                e.in_progress += started(&b.progress) as u32;
            }
        }
        out.extend(names.into_values());
        out.sort_by_cached_key(|a| fold(&a.name));
        out
    }

    /// An author (by id; not filtered by the view), its passing books and
    /// the series they are in.
    pub fn author_detail(&self, id: &str) -> Option<(BookAuthor, Vec<Audiobook>, Vec<BookSeries>)> {
        let a: BookAuthor = self.group_row("book_authors", id)?;
        Some(self.author_with(a))
    }

    /// An author by name: its row in view, else one made from the books.
    pub fn author_named(
        &self,
        name: &str,
    ) -> Option<(BookAuthor, Vec<Audiobook>, Vec<BookSeries>)> {
        let row = self
            .group_rows::<BookAuthor>("book_authors")
            .into_iter()
            .find(|a| {
                a.name == name
                    && self.in_view(
                        &a.account,
                        a.library.as_deref(),
                        a.library_name.as_deref(),
                        false,
                    )
            });
        let a = row.unwrap_or_else(|| BookAuthor {
            name: name.to_string(),
            ..Default::default()
        });
        let r = self.author_with(a);
        (!r.0.id.is_empty() || !r.1.is_empty()).then_some(r)
    }

    fn author_with(&self, mut a: BookAuthor) -> (BookAuthor, Vec<Audiobook>, Vec<BookSeries>) {
        let mut books = self.author_books(&a, &self.all_books());
        self.order_author(&mut books);
        a.books = books.len() as u32;
        (a.finished, a.in_progress) = tally(&books);
        let ids: HashSet<&str> = books.iter().map(|b| b.id.as_str()).collect();
        let series = self
            .series_filled()
            .into_iter()
            .filter(|(_, b)| b.iter().any(|x| ids.contains(x.id.as_str())))
            .map(|(s, _)| s)
            .collect();
        (a, books, series)
    }
}
