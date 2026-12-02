//! `Scoped`'s music part: the inner adapter's catalog with ids scoped.

use spectra_music_core::model::MusicGenre;

use super::Scoped;
use crate::source::{
    Album, AlbumSort, Artist, BoxFuture, MusicLibrary, Playlist, Res, SearchResult, SourceError,
    SyncAlbum, SyncPlaylist, SyncTrack, Track,
};

impl Scoped {
    fn lib(&self) -> Res<&dyn MusicLibrary> {
        self.inner.music().ok_or(SourceError::Unsupported)
    }
}

impl MusicLibrary for Scoped {
    fn albums(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Album>>> {
        Box::pin(async move { Ok(self.o_albums(self.lib()?.albums(sort, offset, size).await?)) })
    }

    fn artists(&self) -> BoxFuture<'_, Res<Vec<Artist>>> {
        Box::pin(async move {
            let a = self.lib()?.artists().await?;
            Ok(a.into_iter().map(|a| self.o_artist(a)).collect())
        })
    }

    fn artist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Artist, Vec<Album>)>> {
        Box::pin(async move {
            let (a, al) = self.lib()?.artist(self.inn(id)).await?;
            Ok((self.o_artist(a), self.o_albums(al)))
        })
    }

    fn album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<Track>)>> {
        Box::pin(async move {
            let (a, t) = self.lib()?.album(self.inn(id)).await?;
            Ok((self.o_album(a), self.o_tracks(t)))
        })
    }

    fn playlists(&self) -> BoxFuture<'_, Res<Vec<Playlist>>> {
        Box::pin(async move {
            let p = self.lib()?.playlists().await?;
            Ok(p.into_iter().map(|p| self.o_playlist(p)).collect())
        })
    }

    fn playlist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Playlist, Vec<Track>)>> {
        Box::pin(async move {
            let (p, t) = self.lib()?.playlist(self.inn(id)).await?;
            Ok((self.o_playlist(p), self.o_tracks(t)))
        })
    }

    fn track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Track>> {
        Box::pin(async move { Ok(self.o_track(self.lib()?.track(self.inn(id)).await?)) })
    }

    fn search<'a>(&'a self, query: &'a str, count: u32) -> BoxFuture<'a, Res<SearchResult>> {
        Box::pin(async move {
            let r = self.lib()?.search(query, count).await?;
            Ok(SearchResult {
                artists: r.artists.into_iter().map(|a| self.o_artist(a)).collect(),
                albums: self.o_albums(r.albums),
                tracks: self.o_tracks(r.tracks),
            })
        })
    }

    fn library_albums(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<SyncAlbum>>> {
        Box::pin(async move {
            let l = self.lib()?.library_albums(offset, size).await?;
            Ok(l.into_iter()
                .map(|mut a| {
                    a.album = self.o_album(a.album);
                    a
                })
                .collect())
        })
    }

    fn library_album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<SyncTrack>)>> {
        Box::pin(async move {
            let (a, t) = self.lib()?.library_album(self.inn(id)).await?;
            let t = t
                .into_iter()
                .map(|mut s| {
                    s.track = self.o_track(s.track);
                    s
                })
                .collect();
            Ok((self.o_album(a), t))
        })
    }

    fn library_tracks(&self, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<SyncTrack>>> {
        Box::pin(async move {
            let t = self.lib()?.library_tracks(offset, size).await?;
            Ok(t.into_iter()
                .map(|mut s| {
                    s.track = self.o_track(s.track);
                    s
                })
                .collect())
        })
    }

    fn genres(&self) -> BoxFuture<'_, Res<Vec<MusicGenre>>> {
        // Genres are names, merged across accounts: not scoped.
        Box::pin(async move { self.lib()?.genres().await })
    }

    fn genre_albums<'a>(
        &'a self,
        genre: &'a str,
        offset: u32,
        size: u32,
    ) -> BoxFuture<'a, Res<Vec<Album>>> {
        Box::pin(
            async move { Ok(self.o_albums(self.lib()?.genre_albums(genre, offset, size).await?)) },
        )
    }

    fn songs(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Track>>> {
        Box::pin(async move { Ok(self.o_tracks(self.lib()?.songs(sort, offset, size).await?)) })
    }

    fn library_playlists(&self) -> BoxFuture<'_, Res<Vec<SyncPlaylist>>> {
        Box::pin(async move {
            let l = self.lib()?.library_playlists().await?;
            Ok(l.into_iter()
                .map(|mut p| {
                    p.playlist = self.o_playlist(p.playlist);
                    p
                })
                .collect())
        })
    }

    fn scan_status(&self) -> BoxFuture<'_, Res<Option<String>>> {
        Box::pin(async move { self.lib()?.scan_status().await })
    }

    fn starred_tracks(&self) -> BoxFuture<'_, Res<Option<Vec<String>>>> {
        Box::pin(async move {
            let s = self.lib()?.starred_tracks().await?;
            Ok(s.map(|ids| ids.iter().map(|i| self.out(i)).collect()))
        })
    }
}
