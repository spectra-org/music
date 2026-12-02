//! Authors, series and collections in the store:
//! the server's rows as the model's JSON (`book_authors`, `book_series`,
//! `book_collections`), replaced per account by a sync. Counts are the
//! store's: only books (and episodes) that pass the filters count, and a
//! group left with none leaves every list (it still opens by id). An
//! account without rows yet (before its first sync with this, or a server
//! without them) gets authors and series from its books' names (`id`
//! empty: open by name).

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::params;
use serde::de::DeserializeOwned;
use spectra_music_core::model::{
    Audiobook, BookAuthor, BookCollection, BookSeries, MediaProgress, MusicItem,
};

use super::super::Library;
use super::super::text::fold;
use super::json;

const TABLES: [&str; 3] = ["book_authors", "book_series", "book_collections"];

fn finished(p: &Option<MediaProgress>) -> bool {
    p.as_ref().is_some_and(|p| p.finished)
}

fn started(p: &Option<MediaProgress>) -> bool {
    p.as_ref().is_some_and(|p| p.in_progress())
}

/// Finished and in progress among `books`.
fn tally(books: &[Audiobook]) -> (u32, u32) {
    let n = |f: fn(&Option<MediaProgress>) -> bool| {
        books.iter().filter(|b| f(&b.progress)).count() as u32
    };
    (n(finished), n(started))
}

/// The first three books' ids (a stacked cover).
fn front(books: &[Audiobook]) -> Vec<String> {
    books.iter().take(3).map(|b| b.id.clone()).collect()
}

/// An author's or a series' library matches a book's (either unknown: yes).
fn same_lib(a: &Option<String>, b: &Option<String>) -> bool {
    a.is_none() || b.is_none() || a == b
}

/// A series with its passing books (places from its entries).
type Filled = (BookSeries, Vec<Audiobook>);

impl Library {
    /// One account's authors, series and collections after a sync.
    pub fn put_groups(
        &mut self,
        account: &str,
        authors: &[BookAuthor],
        series: &[BookSeries],
        collections: &[BookCollection],
    ) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        for t in TABLES {
            tx.execute(&format!("DELETE FROM {t} WHERE account = ?1"), [account])?;
        }
        let put = |t: &str, id: &str, name: &str, j: String| {
            tx.execute(
                &format!(
                    "INSERT OR REPLACE INTO {t}(id, account, key, json) VALUES (?1, ?2, ?3, ?4)"
                ),
                params![id, account, fold(name), j],
            )
        };
        for a in authors {
            put("book_authors", &a.id, &a.name, json(a))?;
        }
        for s in series {
            put("book_series", &s.id, &s.name, json(s))?;
        }
        for c in collections {
            put("book_collections", &c.id, &c.name, json(c))?;
        }
        tx.commit()
    }

    pub(super) fn group_rows<T: DeserializeOwned>(&self, table: &str) -> Vec<T> {
        let sql = format!(
            "SELECT json FROM {table} WHERE 1{} ORDER BY key",
            self.only_sql("account")
        );
        self.rows(&sql, &[])
    }

    fn group_row<T: DeserializeOwned>(&self, table: &str, id: &str) -> Option<T> {
        self.rows(&format!("SELECT json FROM {table} WHERE id = ?1"), &[id])
            .pop()
    }

    fn accounts_with(&self, table: &str) -> HashSet<String> {
        self.rows::<String>(
            &format!("SELECT json_quote(account) FROM {table} GROUP BY account"),
            &[],
        )
        .into_iter()
        .collect()
    }

    fn author_books(&self, a: &BookAuthor, books: &[Audiobook]) -> Vec<Audiobook> {
        books
            .iter()
            .filter(|b| {
                (a.account.is_empty() || b.account == a.account)
                    && same_lib(&a.library, &b.library)
                    && b.authors.contains(&a.name)
            })
            .cloned()
            .collect()
    }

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

    /// A series' passing books in its order, counts and cover set.
    fn fill_series(&self, mut s: BookSeries, by_id: &HashMap<String, Audiobook>) -> Filled {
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
    fn series_filled(&self) -> Vec<Filled> {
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

    /// A collection's passing items in order (books and episodes).
    fn fill_collection(
        &self,
        mut c: BookCollection,
        books: &HashMap<String, Audiobook>,
    ) -> (BookCollection, Vec<MusicItem>) {
        let episodes: HashMap<String, _> = if c.media == "podcast" {
            self.episodes_where("1", &[], true)
                .into_iter()
                .map(|e| (e.id.clone(), e))
                .collect()
        } else {
            HashMap::new()
        };
        let items: Vec<MusicItem> = c
            .entries
            .iter()
            .filter_map(|id| match (books.get(id), episodes.get(id)) {
                (Some(b), _) => Some(MusicItem::Book(b.clone())),
                (_, Some(e)) => Some(MusicItem::Episode(e.clone())),
                _ => None,
            })
            .collect();
        let (mut fin, mut prog, mut secs) = (0, 0, 0);
        for i in &items {
            let (p, d) = match i {
                MusicItem::Book(b) => (&b.progress, b.duration),
                MusicItem::Episode(e) => (&e.progress, e.duration),
                _ => continue,
            };
            fin += finished(p) as u32;
            prog += started(p) as u32;
            secs += d;
        }
        c.entries.clear();
        c.books = items.len() as u32;
        c.finished = fin;
        c.in_progress = prog;
        c.front = items.iter().take(3).map(|i| i.id().to_string()).collect();
        c.duration = secs;
        c.cover = items.iter().find_map(|i| match i {
            MusicItem::Book(b) => b.cover.clone(),
            MusicItem::Episode(e) => e.cover.clone(),
            _ => None,
        });
        (c, items)
    }

    fn book_map(&self) -> HashMap<String, Audiobook> {
        self.all_books()
            .into_iter()
            .map(|b| (b.id.clone(), b))
            .collect()
    }

    /// Collections and playlists in view (`media`: only those of a kind)
    /// with passing items, by name.
    pub fn book_collections(&self, media: Option<&str>) -> Vec<BookCollection> {
        let books = self.book_map();
        self.group_rows::<BookCollection>("book_collections")
            .into_iter()
            .filter(|c| media.is_none_or(|m| c.media == m))
            .filter(|c| {
                self.in_view(
                    &c.account,
                    c.library.as_deref(),
                    c.library_name.as_deref(),
                    false,
                )
            })
            .map(|c| self.fill_collection(c, &books).0)
            .filter(|c| c.books > 0)
            .collect()
    }

    /// A collection (by id) and its passing items in order.
    pub fn collection_detail(&self, id: &str) -> Option<(BookCollection, Vec<MusicItem>)> {
        let c: BookCollection = self.group_row("book_collections", id)?;
        Some(self.fill_collection(c, &self.book_map()))
    }
}

#[cfg(test)]
mod tests;
