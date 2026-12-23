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
}
mod authors;
mod collections;
mod series;

#[cfg(test)]
mod tests;
