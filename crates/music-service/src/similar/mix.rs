//! Instant mixes: a track of the seed first, then suggestions like
//! it (up to `MIX_SIZE` in all). The seed is a track, an album, an artist
//! or a playlist; the store answers it when it can, else the server.

use std::collections::HashSet;
use std::sync::Mutex;

use super::Catalog;
use super::{Ask, Rng, Seed, SimilarSource, suggest};
use crate::library::Library;
use crate::source::{Res, SourceError, Track};

pub const MIX_SIZE: usize = 50;
/// Playlist tracks the mix is seeded from.
const PLAYLIST_SEEDS: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MixSeed {
    Track(String),
    Album(String),
    Artist(String),
    Playlist(String),
}

impl MixSeed {
    /// `kind`: `track` (default), `album`, `artist` or `playlist`.
    pub fn parse(kind: Option<&str>, id: String) -> Option<Self> {
        Some(match kind {
            None | Some("track") => Self::Track(id),
            Some("album") => Self::Album(id),
            Some("artist") => Self::Artist(id),
            Some("playlist") => Self::Playlist(id),
            Some(_) => return None,
        })
    }
}

pub async fn mix(
    seed: &MixSeed,
    sim: Option<&dyn SimilarSource>,
    src: Option<&dyn Catalog>,
    lib: &Mutex<Library>,
    rng: &mut Rng,
) -> Res<Vec<Track>> {
    let (first, seeds) = seeds_of(seed, src, lib, rng).await?;
    let ask = Ask {
        seeds,
        exclude: HashSet::from([first.item.id.clone()]),
        after: Some(first.item.artist.clone()),
        count: MIX_SIZE - 1,
    };
    let rest = suggest(sim, src, lib, &ask, rng).await;
    Ok(std::iter::once(first).chain(rest).collect())
}

fn stored<T>(lib: &Mutex<Library>, f: impl FnOnce(&Library) -> Option<T>) -> Option<T> {
    f(&lib.lock().unwrap_or_else(|e| e.into_inner()))
}

fn need(src: Option<&dyn Catalog>) -> Res<&dyn Catalog> {
    src.ok_or(SourceError::Network)
}

/// The first track and the seeds the rest are like.
async fn seeds_of(
    seed: &MixSeed,
    src: Option<&dyn Catalog>,
    lib: &Mutex<Library>,
    rng: &mut Rng,
) -> Res<(Track, Vec<Seed>)> {
    match seed {
        MixSeed::Track(id) => {
            let t = match stored(lib, |l| l.track(id)) {
                Some(t) => t,
                None => need(src)?.track(id).await?,
            };
            Ok((t.clone(), vec![Seed::Track(t.item)]))
        }
        MixSeed::Album(id) => {
            let (a, tracks) = match stored(lib, |l| l.album(id)) {
                Some(x) => x,
                None => need(src)?.album(id).await?,
            };
            let first = any(tracks, rng)?;
            let album = Seed::Album {
                id: a.item.id,
                artist_id: a.item.artist_id,
                artist: a.item.artist,
            };
            Ok((first.clone(), vec![album, Seed::Track(first.item)]))
        }
        MixSeed::Artist(id) => {
            let n = rng.draw();
            let (artist, mut tracks) = match stored(lib, |l| l.artist(id)) {
                Some((a, _)) => (
                    a,
                    stored(lib, |l| Some(l.artist_tracks(id, 1, n))).unwrap_or_default(),
                ),
                None => (need(src)?.artist(id).await?.0, Vec::new()),
            };
            if tracks.is_empty()
                && let Some(src) = src
            {
                tracks = src
                    .top_songs(&artist.item.name, 10)
                    .await
                    .unwrap_or_default();
                if tracks.is_empty()
                    && let Ok((_, albums)) = src.artist(id).await
                    && let Some(al) = albums.first()
                {
                    tracks = src
                        .album(&al.item.id)
                        .await
                        .map(|x| x.1)
                        .unwrap_or_default();
                }
            }
            let first = any(tracks, rng)?;
            let a = Seed::Artist {
                id: artist.item.id,
                name: artist.item.name,
            };
            Ok((first.clone(), vec![a, Seed::Track(first.item)]))
        }
        MixSeed::Playlist(id) => {
            let mut tracks = match stored(lib, |l| l.playlist(id)) {
                Some((_, t)) if !t.is_empty() => t,
                _ => need(src)?.playlist(id).await?.1,
            };
            let mut picked = Vec::new();
            while picked.len() < PLAYLIST_SEEDS && !tracks.is_empty() {
                let i = rng.below(tracks.len());
                picked.push(tracks.swap_remove(i));
            }
            let first = picked.first().cloned().ok_or(SourceError::NotFound)?;
            Ok((
                first,
                picked.into_iter().map(|t| Seed::Track(t.item)).collect(),
            ))
        }
    }
}

fn any(mut tracks: Vec<Track>, rng: &mut Rng) -> Res<Track> {
    if tracks.is_empty() {
        return Err(SourceError::NotFound);
    }
    let i = rng.below(tracks.len());
    Ok(tracks.swap_remove(i))
}
