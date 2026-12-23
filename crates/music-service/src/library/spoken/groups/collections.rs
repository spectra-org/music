//! Collections and playlists of audiobooks.

use super::*;

impl Library {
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
}
