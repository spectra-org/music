//! `Abs` libraries: asked once. `hide_libraries`
//! leaves some out of everything (never listed, synced or played from);
//! `separate_libraries` only marks them, the store keeps them apart. Items
//! carry their library's id and name. A config entry that names no
//! library: one log line (it is the user's own text, never the server's).

use spectra_music_core::config::names_library;
use spectra_music_core::model::MusicLibraryRef;

use super::{Abs, raw};
use crate::source::{Res, SourceError};

/// The model's media kind of an ABS library type.
fn media_of(t: &str) -> Option<&'static str> {
    match t {
        "book" => Some("audiobook"),
        "podcast" => Some("podcast"),
        _ => None,
    }
}

impl Abs {
    /// The config's `hide_libraries` and `separate_libraries`.
    pub fn with_libraries(self, hide: Vec<String>, separate: Vec<String>) -> Self {
        self.set_rules(hide, separate);
        self
    }

    /// New `hide_libraries` / `separate_libraries` (changed in the app).
    pub fn set_rules(&self, hide: Vec<String>, separate: Vec<String>) {
        *self.rules.lock().unwrap_or_else(|e| e.into_inner()) = (hide, separate);
    }

    fn rules(&self) -> (Vec<String>, Vec<String>) {
        self.rules.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn named_in(list: &[String], l: &raw::Library) -> bool {
        list.iter().any(|e| names_library(e, &l.id, &l.name))
    }

    fn hidden(&self, l: &raw::Library) -> bool {
        Self::named_in(&self.rules().0, l)
    }

    /// Every library, asked once; the first answer checks the config's
    /// entries against it.
    async fn all_libraries(&self) -> Res<Vec<raw::Library>> {
        let known = self
            .libraries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(l) = known {
            return Ok(l);
        }
        let l: raw::Libraries = self.get("/api/libraries", &[]).await?;
        let (hide, separate) = self.rules();
        for (what, list) in [("hide_libraries", &hide), ("separate_libraries", &separate)] {
            for e in list {
                if !l.libraries.iter().any(|x| names_library(e, &x.id, &x.name)) {
                    eprintln!(
                        "music: accounts.{}: {what} entry {e:?} names no library (see spectra-music libraries)",
                        self.identity.account
                    );
                }
            }
        }
        *self.libraries.lock().unwrap_or_else(|e| e.into_inner()) = Some(l.libraries.clone());
        Ok(l.libraries)
    }

    /// The libraries of `media` (`book` or `podcast`) that are not hidden.
    pub(super) async fn libraries_of(&self, media: &str) -> Res<Vec<raw::Library>> {
        Ok(self
            .all_libraries()
            .await?
            .into_iter()
            .filter(|l| l.media_type == media && !self.hidden(l))
            .collect())
    }

    /// The libraries not hidden, once known.
    pub(super) fn visible(&self) -> Option<Vec<raw::Library>> {
        let l = self
            .libraries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()?;
        Some(l.into_iter().filter(|x| !self.hidden(x)).collect())
    }

    /// `state.music.accounts[].libraries`.
    pub(super) fn library_refs(&self) -> Vec<MusicLibraryRef> {
        let l = self
            .libraries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_default();
        l.iter()
            .filter_map(|x| {
                Some(MusicLibraryRef {
                    id: x.id.clone(),
                    name: x.name.clone(),
                    media: media_of(&x.media_type)?.into(),
                    hidden: self.hidden(x),
                    separate: !self.hidden(x) && Self::named_in(&self.rules().1, x),
                    changed: false,
                })
            })
            .collect()
    }

    /// The name of library `id` for an item asked by its id; a hidden
    /// library's items are not found.
    pub(super) async fn library_name(&self, id: &str) -> Res<Option<String>> {
        if id.is_empty() {
            return Ok(None);
        }
        let all = self.all_libraries().await?;
        match all.iter().find(|l| l.id == id) {
            Some(l) if self.hidden(l) => Err(SourceError::NotFound),
            Some(l) => Ok(Some(l.name.clone())),
            None => Ok(None),
        }
    }
}

/// An item's library fields from the library it was listed in.
pub(super) fn tag(lib: &raw::Library) -> (Option<String>, Option<String>) {
    (Some(lib.id.clone()), Some(lib.name.clone()))
}
