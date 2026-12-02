//! The provider port as the service uses it: the port's types live in
//! music-core (`provider`); here are the service's wrappers around it:
//! `scoped` (ids per account) and `fleet` (every account as one).

pub use spectra_music_core::provider::*;

pub mod fleet;
pub mod scoped;

pub use fleet::Fleet;
pub use scoped::Scoped;

use std::sync::Arc;

/// Providers used instead of clients built from the accounts (tests), by
/// account name; the name "" serves every account.
#[derive(Clone, Default)]
pub struct Fixed(pub Vec<(String, Arc<dyn Provider>)>);

impl Fixed {
    /// One provider for every account.
    pub fn any(p: Arc<dyn Provider>) -> Self {
        Self(vec![(String::new(), p)])
    }

    pub fn get(&self, account: &str) -> Option<Arc<dyn Provider>> {
        self.0
            .iter()
            .find(|(n, _)| n == account)
            .or_else(|| self.0.iter().find(|(n, _)| n.is_empty()))
            .map(|(_, p)| p.clone())
    }
}

#[cfg(test)]
pub(crate) mod fake;
