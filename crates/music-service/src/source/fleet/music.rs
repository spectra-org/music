//! `Fleet`'s music part: one item's calls routed by its id, lists merged
//! across the music providers.

use std::collections::BTreeMap;

use spectra_music_core::model::MusicGenre;

use super::Fleet;
use super::merge::{fold, gather, interleave};
use crate::library::fold as fold_name;
use crate::source::{
    Album, AlbumSort, Artist, BoxFuture, MusicLibrary, Playlist, Provider, Res, SearchResult,
    SourceError, Track,
};

impl Fleet {
    fn lib_of(&self, id: &str) -> Res<&dyn MusicLibrary> {
        self.route(id)?.music().ok_or(SourceError::Unsupported)
    }
}

impl MusicLibrary for Fleet {
    fn albums(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Album>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::albums(m.as_ref(), sort, offset, size).await);
            }
            Ok(fold(interleave(gather(r)?)))
        })
    }

    fn artists(&self) -> BoxFuture<'_, Res<Vec<Artist>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::artists(m.as_ref()).await);
            }
            let mut all: Vec<Artist> = gather(r)?.into_iter().flatten().collect();
            all.sort_by_cached_key(|a| fold_name(&a.item.name));
            Ok(fold(all))
        })
    }

    fn artist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Artist, Vec<Album>)>> {
        Box::pin(async move { self.lib_of(id)?.artist(id).await })
    }

    fn album<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Album, Vec<Track>)>> {
        Box::pin(async move { self.lib_of(id)?.album(id).await })
    }

    fn playlists(&self) -> BoxFuture<'_, Res<Vec<Playlist>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::playlists(m.as_ref()).await);
            }
            Ok(gather(r)?.into_iter().flatten().collect())
        })
    }

    fn playlist<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<(Playlist, Vec<Track>)>> {
        Box::pin(async move { self.lib_of(id)?.playlist(id).await })
    }

    fn track<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Track>> {
        Box::pin(async move { self.lib_of(id)?.track(id).await })
    }

    fn search<'a>(&'a self, query: &'a str, count: u32) -> BoxFuture<'a, Res<SearchResult>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::search(m.as_ref(), query, count).await);
            }
            let all = gather(r)?;
            let (mut ar, mut al, mut tr) = (Vec::new(), Vec::new(), Vec::new());
            for s in all {
                ar.push(s.artists);
                al.push(s.albums);
                tr.push(s.tracks);
            }
            Ok(SearchResult {
                artists: fold(interleave(ar)),
                albums: fold(interleave(al)),
                tracks: fold(interleave(tr)),
            })
        })
    }

    fn genres(&self) -> BoxFuture<'_, Res<Vec<MusicGenre>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::genres(m.as_ref()).await);
            }
            // One genre per name, its counts summed.
            let mut by: BTreeMap<String, MusicGenre> = BTreeMap::new();
            for g in gather(r)?.into_iter().flatten() {
                let e = by.entry(g.name.clone()).or_insert_with(|| MusicGenre {
                    id: g.id.clone(),
                    name: g.name.clone(),
                    albums: 0,
                    songs: 0,
                });
                e.albums += g.albums;
                e.songs += g.songs;
            }
            Ok(by.into_values().collect())
        })
    }

    fn genre_albums<'a>(
        &'a self,
        genre: &'a str,
        offset: u32,
        size: u32,
    ) -> BoxFuture<'a, Res<Vec<Album>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::genre_albums(m.as_ref(), genre, offset, size).await);
            }
            Ok(fold(interleave(gather(r)?)))
        })
    }

    fn songs(&self, sort: AlbumSort, offset: u32, size: u32) -> BoxFuture<'_, Res<Vec<Track>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::songs(m.as_ref(), sort, offset, size).await);
            }
            Ok(fold(interleave(gather(r)?)))
        })
    }

    fn starred_tracks(&self) -> BoxFuture<'_, Res<Option<Vec<String>>>> {
        Box::pin(async move {
            let mut r = Vec::new();
            for m in self.music_members() {
                r.push(MusicLibrary::starred_tracks(m.as_ref()).await);
            }
            let known: Vec<Vec<String>> = gather(r)?.into_iter().flatten().collect();
            Ok((!known.is_empty()).then(|| known.concat()))
        })
    }
}
