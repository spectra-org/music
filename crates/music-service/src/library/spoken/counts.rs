//! What passes the filters, for `state.music.spoken`:
//! books and shows in the merged pages (separate libraries
//! left out) and each separate library (a space) with its own count, so
//! the app shows a kind or a space only while something of it is there.

use std::collections::BTreeMap;

use spectra_music_core::model::{Audiobook, MusicSpaceInfo, PodcastShow};

use super::super::Library;

/// Merged books and shows, and the spaces.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpokenCounts {
    pub books: u32,
    pub shows: u32,
    pub collections: u32,
    pub spaces: Vec<MusicSpaceInfo>,
}

impl Library {
    pub fn spoken_counts(&self) -> SpokenCounts {
        let mut c = SpokenCounts::default();
        // (account, library id) -> the space.
        let mut spaces: BTreeMap<(String, String), MusicSpaceInfo> = BTreeMap::new();
        let mut add = |account: &str, lib: &Option<String>, name: &Option<String>, media: &str| {
            let (Some(id), true) = (
                lib,
                self.is_separate(account, lib.as_deref(), name.as_deref()),
            ) else {
                return false;
            };
            let s = spaces
                .entry((account.to_string(), id.clone()))
                .or_insert_with(|| MusicSpaceInfo {
                    id: id.clone(),
                    name: name.clone().unwrap_or_default(),
                    account: account.to_string(),
                    media: media.into(),
                    count: 0,
                });
            s.count += 1;
            true
        };
        let books: Vec<Audiobook> = self.rows("SELECT json FROM books", &[]);
        for b in books.iter().filter(|b| {
            (self.show_explicit || !b.explicit)
                && !self.is_hidden(&b.account, b.library.as_deref(), b.library_name.as_deref())
        }) {
            if !add(&b.account, &b.library, &b.library_name, "audiobook") {
                c.books += 1;
            }
        }
        // A show whose every episode is explicit counts as explicit.
        let dirty = self.all_explicit_shows();
        let shows: Vec<PodcastShow> = self.rows("SELECT json FROM shows", &[]);
        let passes = |s: &&PodcastShow| {
            (self.show_explicit || (!s.explicit && !dirty.contains(&s.id)))
                && !self.is_hidden(&s.account, s.library.as_deref(), s.library_name.as_deref())
        };
        for s in shows.iter().filter(passes) {
            if !add(&s.account, &s.library, &s.library_name, "podcast") {
                c.shows += 1;
            }
        }
        c.spaces = spaces.into_values().collect();
        c.collections = self.book_collections(Some("audiobook")).len() as u32;
        c
    }
}
