//! `Scoped`: one account's provider with every id scoped. Ids going
//! out (items, their artist/album links, cover ids, starred ids) become
//! `<account>:<id>`; ids coming in lose the prefix. Written once for every
//! adapter, so an adapter only ever sees its server's own ids.

use std::sync::Arc;

use spectra_music_core::model::{
    Audiobook, MusicAlbum, MusicArtist, MusicPlaylist, MusicTrack, PodcastEpisode, PodcastShow,
};
use spectra_music_core::provider::ids;

use super::{
    Audiobooks, BoxFuture, Capabilities, Covered, Covers, Identity, LyricsSource, MusicLibrary,
    Podcasts, Progress, Provider, Res, Scrobbles, ServerInfo, Similar, Stars, Streams,
};

mod music;
mod parts;
mod spoken;

pub struct Scoped {
    inner: Arc<dyn Provider>,
    identity: Identity,
}

impl Scoped {
    pub fn new(account: &str, inner: Arc<dyn Provider>) -> Self {
        let identity = Identity {
            account: account.to_string(),
            kind: inner.identity().kind,
        };
        Self { inner, identity }
    }

    pub fn account(&self) -> &str {
        &self.identity.account
    }

    /// `<account>:<id>`.
    pub fn out(&self, id: &str) -> String {
        ids::scope(self.account(), id)
    }

    fn out_opt(&self, id: &Option<String>) -> Option<String> {
        id.as_deref().map(|i| self.out(i))
    }

    /// The server's id: the own prefix dropped (an unscoped id as it is).
    pub fn inn<'a>(&self, id: &'a str) -> &'a str {
        match ids::split(id) {
            Some((a, rest)) if a == self.account() => rest,
            _ => id,
        }
    }

    pub fn o_track(&self, t: Covered<MusicTrack>) -> Covered<MusicTrack> {
        let mut m = t.item;
        m.id = self.out(&m.id);
        m.artist_id = self.out_opt(&m.artist_id);
        m.album_id = self.out_opt(&m.album_id);
        m.account = self.account().to_string();
        Covered::new(m, self.out_opt(&t.cover))
    }

    pub fn o_album(&self, a: Covered<MusicAlbum>) -> Covered<MusicAlbum> {
        let mut m = a.item;
        m.id = self.out(&m.id);
        m.artist_id = self.out_opt(&m.artist_id);
        m.account = self.account().to_string();
        Covered::new(m, self.out_opt(&a.cover))
    }

    pub fn o_artist(&self, a: Covered<MusicArtist>) -> Covered<MusicArtist> {
        let mut m = a.item;
        m.id = self.out(&m.id);
        m.account = self.account().to_string();
        Covered::new(m, self.out_opt(&a.cover))
    }

    pub fn o_playlist(&self, p: Covered<MusicPlaylist>) -> Covered<MusicPlaylist> {
        let mut m = p.item;
        m.id = self.out(&m.id);
        m.account = self.account().to_string();
        Covered::new(m, self.out_opt(&p.cover))
    }

    pub fn o_show(&self, mut s: PodcastShow) -> PodcastShow {
        s.id = self.out(&s.id);
        s.cover = self.out_opt(&s.cover);
        s.account = self.account().to_string();
        s
    }

    pub fn o_episode(&self, mut e: PodcastEpisode) -> PodcastEpisode {
        e.id = self.out(&e.id);
        e.show_id = self.out(&e.show_id);
        e.cover = self.out_opt(&e.cover);
        e.account = self.account().to_string();
        e
    }

    pub fn o_book(&self, mut b: Audiobook) -> Audiobook {
        b.id = self.out(&b.id);
        b.cover = self.out_opt(&b.cover);
        b.account = self.account().to_string();
        b
    }

    fn o_tracks(&self, t: Vec<Covered<MusicTrack>>) -> Vec<Covered<MusicTrack>> {
        t.into_iter().map(|t| self.o_track(t)).collect()
    }

    fn o_albums(&self, a: Vec<Covered<MusicAlbum>>) -> Vec<Covered<MusicAlbum>> {
        a.into_iter().map(|a| self.o_album(a)).collect()
    }
}

impl Provider for Scoped {
    fn identity(&self) -> &Identity {
        &self.identity
    }
    fn libraries(&self) -> Vec<spectra_music_core::model::MusicLibraryRef> {
        self.inner.libraries()
    }
    fn set_libraries(&self, hide: Vec<String>, separate: Vec<String>) {
        self.inner.set_libraries(hide, separate);
    }
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }
    fn ping(&self) -> BoxFuture<'_, Res<ServerInfo>> {
        self.inner.ping()
    }
    fn music(&self) -> Option<&dyn MusicLibrary> {
        self.inner.music().map(|_| self as &dyn MusicLibrary)
    }
    fn podcasts(&self) -> Option<&dyn Podcasts> {
        self.inner.podcasts().map(|_| self as &dyn Podcasts)
    }
    fn audiobooks(&self) -> Option<&dyn Audiobooks> {
        self.inner.audiobooks().map(|_| self as &dyn Audiobooks)
    }
    fn stars(&self) -> Option<&dyn Stars> {
        self.inner.stars().map(|_| self as &dyn Stars)
    }
    fn scrobbles(&self) -> Option<&dyn Scrobbles> {
        self.inner.scrobbles().map(|_| self as &dyn Scrobbles)
    }
    fn lyrics(&self) -> Option<&dyn LyricsSource> {
        self.inner.lyrics().map(|_| self as &dyn LyricsSource)
    }
    fn similar(&self) -> Option<&dyn Similar> {
        self.inner.similar().map(|_| self as &dyn Similar)
    }
    fn covers(&self) -> Option<&dyn Covers> {
        self.inner.covers().map(|_| self as &dyn Covers)
    }
    fn progress(&self) -> Option<&dyn Progress> {
        self.inner.progress().map(|_| self as &dyn Progress)
    }
    fn streams(&self) -> Option<&dyn Streams> {
        self.inner.streams().map(|_| self as &dyn Streams)
    }
}

#[cfg(test)]
mod tests;
