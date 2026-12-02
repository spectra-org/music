//! `Fleet`: every account's provider as one. Calls about one item go
//! to the account in front of its id (an unscoped id: the default
//! account, the first); lists are merged across every provider that has
//! the part (music: all music providers), or only one account's when a
//! view asks for it (`only`). A provider that fails while others answer is
//! left out of a merged list; all failing gives the first error.
//!
//! Duplicates across providers are not folded yet: the hook
//! is `merge::fold`, which keeps everything for now.

use std::sync::Arc;

use spectra_music_core::provider::ids::Scope;

use super::{Provider, Res, Scoped, SourceError};

mod merge;
mod music;
mod parts;
mod spoken;

pub struct Fleet {
    members: Vec<Arc<Scoped>>,
    scope: Scope,
}

impl Fleet {
    /// `members` in config order (the first is the default account).
    pub fn new(members: Vec<Arc<Scoped>>) -> Self {
        let scope = Scope::new(members.iter().map(|m| m.account().to_string()));
        Self { members, scope }
    }

    pub fn members(&self) -> &[Arc<Scoped>] {
        &self.members
    }

    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    pub fn member(&self, account: &str) -> Option<&Arc<Scoped>> {
        self.members.iter().find(|m| m.account() == account)
    }

    /// The provider that owns `id`.
    pub fn route(&self, id: &str) -> Res<&Arc<Scoped>> {
        let (a, _) = self.scope.resolve(id).ok_or(SourceError::Unsupported)?;
        self.member(a).ok_or(SourceError::Unsupported)
    }

    /// One account's fleet (a view's `account` filter); `None`: all.
    pub fn only(&self, account: Option<&str>) -> Fleet {
        match account {
            None => Fleet::new(self.members.clone()),
            Some(a) => Fleet {
                members: self.member(a).into_iter().cloned().collect(),
                scope: self.scope.clone(),
            },
        }
    }

    /// The members that have the music part.
    fn music_members(&self) -> impl Iterator<Item = &Arc<Scoped>> {
        self.members.iter().filter(|m| m.music().is_some())
    }
}

#[cfg(test)]
mod tests;
