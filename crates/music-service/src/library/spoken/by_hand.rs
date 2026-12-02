//! Series orders set by hand: when the server has neither places
//! nor years, only the listener knows the order. Kept by the service in
//! `music/series-order.json` (series key → book ids) and handed to the
//! store, which puts those books first in that order (the rest after, in
//! the inferred order). A series' key is its id, or `name:<name>` for one
//! made from the books' names.

use std::collections::HashMap;

use spectra_music_core::model::{Audiobook, BookSeries};

use super::super::Library;
use super::order::{by_hand, sort_author, sort_series};

/// A series' key in `music/series-order.json`.
pub fn series_key(id: &str, name: &str) -> String {
    if id.is_empty() {
        format!("name:{name}")
    } else {
        id.to_string()
    }
}

impl Library {
    pub fn set_series_orders(&mut self, o: HashMap<String, Vec<String>>) {
        self.series_orders = o;
    }

    /// The order set by hand for a series (by its id, else its name).
    fn hand(&self, id: &str, name: &str) -> &[String] {
        [id, &series_key("", name)]
            .iter()
            .filter(|k| !k.is_empty())
            .find_map(|k| self.series_orders.get(*k))
            .map_or(&[], Vec::as_slice)
    }

    /// A series' id by its name (none: made from names).
    fn series_id(&self, name: &str) -> String {
        if self.series_orders.is_empty() {
            return String::new();
        }
        self.group_rows::<BookSeries>("book_series")
            .into_iter()
            .find(|s| s.name == name)
            .map(|s| s.id)
            .unwrap_or_default()
    }

    /// A series' books in order: inferred, then by hand (`true`: an order
    /// by hand applied).
    pub(super) fn order_series(&self, id: &str, name: &str, v: &mut [Audiobook]) -> bool {
        sort_series(v);
        let id = if id.is_empty() {
            self.series_id(name)
        } else {
            id.to_string()
        };
        let hand = self.hand(&id, name);
        by_hand(v, hand);
        !hand.is_empty()
    }

    /// An author's books: each series' run in its order (by hand too).
    pub(super) fn order_author(&self, v: &mut [Audiobook]) {
        sort_author(v);
        if self.series_orders.is_empty() {
            return;
        }
        let mut i = 0;
        while i < v.len() {
            let name = v[i].series.clone();
            let n = v[i..].iter().take_while(|b| b.series == name).count();
            if let Some(name) = name {
                let id = self.series_id(&name);
                by_hand(&mut v[i..i + n], self.hand(&id, &name));
            }
            i += n;
        }
    }
}

#[cfg(test)]
mod tests;
