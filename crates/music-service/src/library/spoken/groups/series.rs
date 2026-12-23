//! Series of audiobooks, in view and by name.

use super::*;

impl Library {
    /// Every series in view with passing books.
    pub fn book_series(&self) -> Vec<BookSeries> {
        self.series_filled()
            .into_iter()
            .filter(|(s, _)| s.books > 0)
            .map(|(s, _)| s)
            .collect()
    }

    /// A series (by id) and its passing books in order.
    pub fn series_detail(&self, id: &str) -> Option<Filled> {
        let s: BookSeries = self.group_row("book_series", id)?;
        let by_id = self
            .all_books()
            .into_iter()
            .map(|b| (b.id.clone(), b))
            .collect();
        Some(self.fill_series(s, &by_id))
    }

    /// A series by name (its row in view, else made from the books).
    pub fn series_named(&self, name: &str) -> Option<Filled> {
        self.series_filled()
            .into_iter()
            .find(|(s, _)| s.name == name)
    }

    /// A series' passing books in its order, counts and cover set.
    pub(super) fn fill_series(
        &self,
        mut s: BookSeries,
        by_id: &HashMap<String, Audiobook>,
    ) -> Filled {
        let mut books: Vec<Audiobook> = s
            .entries
            .iter()
            .filter_map(|e| {
                let mut b = by_id.get(&e.book)?.clone();
                b.series = Some(s.name.clone());
                b.series_pos = e.sequence.clone();
                Some(b)
            })
            .collect();
        // ABS orders by place as text and keeps no order without one.
        s.by_hand = self.order_series(&s.id, &s.name, &mut books);
        s.entries.clear();
        s.books = books.len() as u32;
        (s.finished, s.in_progress) = tally(&books);
        s.front = front(&books);
        s.duration = books.iter().map(|b| b.duration).sum();
        s.cover = books.iter().find_map(|b| b.cover.clone());
        (s, books)
    }

    /// Every series in view with its books (rows, then names from the
    /// books of accounts without rows), by name.
    pub(super) fn series_filled(&self) -> Vec<Filled> {
        let books = self.all_books();
        let by_id: HashMap<String, Audiobook> =
            books.iter().map(|b| (b.id.clone(), b.clone())).collect();
        let mut out: Vec<Filled> = self
            .group_rows::<BookSeries>("book_series")
            .into_iter()
            .filter(|s| {
                self.in_view(
                    &s.account,
                    s.library.as_deref(),
                    s.library_name.as_deref(),
                    false,
                )
            })
            .map(|s| self.fill_series(s, &by_id))
            .collect();
        let have = self.accounts_with("book_series");
        let mut names: BTreeMap<String, Vec<Audiobook>> = BTreeMap::new();
        for b in books.iter().filter(|b| !have.contains(&b.account)) {
            if let Some(n) = &b.series {
                names.entry(n.clone()).or_default().push(b.clone());
            }
        }
        for (name, mut v) in names {
            let by_hand = self.order_series("", &name, &mut v);
            let s = BookSeries {
                name,
                books: v.len() as u32,
                finished: tally(&v).0,
                in_progress: tally(&v).1,
                front: front(&v),
                duration: v.iter().map(|b| b.duration).sum(),
                cover: v.iter().find_map(|b| b.cover.clone()),
                by_hand,
                ..Default::default()
            };
            out.push((s, v));
        }
        out.sort_by_cached_key(|(s, _)| fold(&s.name));
        out
    }
}
