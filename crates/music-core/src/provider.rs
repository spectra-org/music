//! The provider port: where media comes from. A provider is one
//! configured account of some server type (an adapter: Subsonic,
//! Audiobookshelf; Jellyfin and local files later). It says who it is
//! (`Identity`), what it can do (`Capabilities`) and hands out one part per
//! capability (`Provider::music`, `stars`, `lyrics`, …): an adapter
//! implements only the parts its server has, every other accessor stays
//! `None`. So an Audiobookshelf adapter is `audiobooks` + `podcasts` +
//! `progress` + `covers` + `streams`, a Subsonic one everything music.
//!
//! Ids are the server's own here; the service scopes them per account
//! (`ids::scope`, `<account>:<id>`) before they reach the store, the
//! protocol or the queue. No runtime in here: futures are boxed std ones.

mod caps;
mod error;
pub mod ids;
mod music;
mod parts;
mod spoken;

pub use caps::{Capabilities, Feature, ProviderKind};
pub use error::{Res, SourceError};
pub use music::{
    Album, AlbumSort, Artist, Covered, MusicLibrary, Playlist, SearchResult, ServerInfo, StarKind,
    SyncAlbum, SyncPlaylist, SyncTrack, Track,
};
pub use parts::{Covers, LyricsQuery, LyricsSource, Opened, Scrobbles, Similar, Stars, Streams};
pub use spoken::{Audiobooks, Podcasts, Progress, SyncShow};

/// A boxed `Send` future (as `spectra_rt::BoxFuture`, without the runtime).
pub type BoxFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

/// Which account a provider is, and of what type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The account name from the config (unique; the id scope).
    pub account: String,
    pub kind: ProviderKind,
}

/// One account's server, by capability. Accessors left at their default
/// say "not offered"; `capabilities` must agree with them (a test checks
/// the Subsonic adapter).
pub trait Provider: Send + Sync {
    fn identity(&self) -> &Identity;
    fn capabilities(&self) -> Capabilities;
    /// Reachable and the credentials taken.
    fn ping(&self) -> BoxFuture<'_, Res<ServerInfo>>;
    /// The server's libraries once known (after a ping), hidden ones
    /// marked; empty for a server without libraries (Subsonic).
    fn libraries(&self) -> Vec<crate::model::MusicLibraryRef> {
        Vec::new()
    }
    /// New library rules (`hide_libraries`, `separate_libraries`, set
    /// in the app), taken at once; nothing for a server without libraries.
    fn set_libraries(&self, _hide: Vec<String>, _separate: Vec<String>) {}
    fn music(&self) -> Option<&dyn MusicLibrary> {
        None
    }
    fn podcasts(&self) -> Option<&dyn Podcasts> {
        None
    }
    fn audiobooks(&self) -> Option<&dyn Audiobooks> {
        None
    }
    fn stars(&self) -> Option<&dyn Stars> {
        None
    }
    fn scrobbles(&self) -> Option<&dyn Scrobbles> {
        None
    }
    fn lyrics(&self) -> Option<&dyn LyricsSource> {
        None
    }
    fn similar(&self) -> Option<&dyn Similar> {
        None
    }
    fn covers(&self) -> Option<&dyn Covers> {
        None
    }
    fn progress(&self) -> Option<&dyn Progress> {
        None
    }
    fn streams(&self) -> Option<&dyn Streams> {
        None
    }
}

#[cfg(test)]
mod tests;
