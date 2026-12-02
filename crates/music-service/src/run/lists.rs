//! The music app's lists on the daemon side: `music_list` kinds
//! `songs`, `genres`, `albums` with `genre`, `artists` with `sort =
//! "frequent"`. From the store once it holds anything, else the server.

use std::collections::HashMap;
use std::sync::Arc;

use spectra_music_core::model::{MusicItem, MusicListReq};

use super::{Entry, Fail, Job, Listing, MAX_PAGE, entry, track_entry};
use crate::library::Library;
use crate::source::{AlbumSort, Fleet, MusicLibrary};

/// Default page size of the paged lists.
const PAGE: u32 = 40;
/// Albums looked at to rank artists before the first sync.
const TOP_SCAN: u32 = 500;

fn size(req: &MusicListReq) -> u32 {
    req.size.unwrap_or(PAGE).clamp(1, MAX_PAGE)
}

fn sort(req: &MusicListReq) -> Result<AlbumSort, &'static str> {
    match &req.sort {
        None => Ok(AlbumSort::Newest),
        Some(s) => AlbumSort::parse(s).ok_or("bad_request"),
    }
}

/// The new kinds and options, or `None` for what `list_job` handles.
pub(super) fn job(req: &MusicListReq) -> Option<Result<Job, &'static str>> {
    let offset = req.offset.unwrap_or(0);
    Some(match req.kind.as_str() {
        "songs" => {
            // Songs default A-Z (the shell's Songs page default).
            let sort = match &req.sort {
                None => Ok(AlbumSort::Alpha),
                Some(_) => sort(req),
            };
            sort.map(|s| Job::Songs(s, offset, size(req)))
        }
        "genres" => Ok(Job::Genres),
        "albums" => {
            let g = req.genre.as_deref()?;
            if g.is_empty() || g.len() > 256 {
                return Some(Err("bad_request"));
            }
            sort(req).map(|s| Job::GenreAlbums(g.to_string(), s, offset, size(req)))
        }
        "artists" => match req.sort.as_deref() {
            None | Some("alpha") => return None,
            Some("frequent") => Ok(Job::TopArtists(size(req))),
            Some(_) => Err("bad_request"),
        },
        _ => return None,
    })
}

/// The offset of a page in a seeded random order (a first page gets a new
/// order), or `None`.
pub(super) fn random_page(job: &Job) -> Option<u32> {
    match job {
        Job::Albums(AlbumSort::Random, offset, _)
        | Job::Songs(AlbumSort::Random, offset, _)
        | Job::GenreAlbums(_, AlbumSort::Random, offset, _) => Some(*offset),
        _ => None,
    }
}

fn albums(v: Vec<crate::source::Album>) -> Vec<Entry> {
    v.into_iter().map(|x| entry(x, MusicItem::Album)).collect()
}

fn genres(v: Vec<spectra_music_core::model::MusicGenre>) -> Vec<Entry> {
    v.into_iter().map(|g| (MusicItem::Genre(g), None)).collect()
}

/// From the store; `None` for kinds this module doesn't own.
pub(super) fn stored(job: &Job, lib: &Library, seed: u64, l: &mut Listing) -> Option<()> {
    match job {
        Job::Songs(sort, offset, size) => {
            let t = lib.songs(*sort, *offset, *size, seed);
            l.more = t.len() as u32 >= *size;
            l.items = t.iter().cloned().map(track_entry).collect();
            l.tracks = t;
        }
        Job::GenreAlbums(g, sort, offset, size) => {
            let a = lib.albums_in(*sort, Some(g), *offset, *size, seed);
            l.more = a.len() as u32 >= *size;
            l.items = albums(a);
        }
        Job::Genres => l.items = genres(lib.genres()),
        Job::TopArtists(size) => {
            l.items = lib
                .top_artists(*size)
                .into_iter()
                .map(|x| entry(x, MusicItem::Artist))
                .collect();
        }
        _ => return None,
    }
    Some(())
}

/// From the server (before the first sync); `None` for other kinds.
pub(super) async fn run(job: &Job, src: &Arc<Fleet>, l: &mut Listing) -> Option<Result<(), Fail>> {
    let r = async {
        match job {
            Job::Songs(sort, offset, size) => {
                let t = src.songs(*sort, *offset, *size).await?;
                l.more = t.len() as u32 >= *size && *sort != AlbumSort::Random;
                l.items = t.iter().cloned().map(track_entry).collect();
                l.tracks = t;
            }
            Job::GenreAlbums(g, _, offset, size) => {
                let a = src.genre_albums(g, *offset, *size).await?;
                l.more = a.len() as u32 >= *size;
                l.items = albums(a);
            }
            Job::Genres => {
                let mut g = src.genres().await?;
                g.sort_by_cached_key(|x| crate::library::fold(&x.name));
                l.items = genres(g);
            }
            Job::TopArtists(size) => {
                // Albums' play counts summed per artist.
                let played = src.albums(AlbumSort::Frequent, 0, TOP_SCAN).await?;
                let mut plays: HashMap<String, u64> = HashMap::new();
                for a in &played {
                    if let Some(id) = &a.item.artist_id {
                        *plays.entry(id.clone()).or_default() += a.item.play_count.unwrap_or(0);
                    }
                }
                let mut top: Vec<_> = src
                    .artists()
                    .await?
                    .into_iter()
                    .filter_map(|a| plays.get(&a.item.id).filter(|n| **n > 0).map(|n| (*n, a)))
                    .collect();
                top.sort_by_key(|x| std::cmp::Reverse(x.0));
                l.items = top
                    .into_iter()
                    .take(*size as usize)
                    .map(|(_, a)| entry(a, MusicItem::Artist))
                    .collect();
            }
            _ => return Ok(false),
        }
        Ok::<_, Fail>(true)
    }
    .await;
    match r {
        Ok(false) => None,
        Ok(true) => Some(Ok(())),
        Err(e) => Some(Err(e)),
    }
}

/// A server answer for an album, playlist or artist the synced store did
/// not hold: kept, so the next look needs no server.
pub(super) fn keep(job: &Job, l: &Listing, lib: &mut Library) -> rusqlite::Result<()> {
    if let Job::Spoken(s) = job {
        return super::spoken_lists::keep(s, l, lib);
    }
    let covered = |e: &Entry| (e.0.clone(), e.1.clone());
    let albums = || -> Vec<crate::source::Album> {
        l.items
            .iter()
            .filter_map(|e| match covered(e) {
                (MusicItem::Album(a), c) => Some(crate::source::Covered::new(a, c)),
                _ => None,
            })
            .collect()
    };
    match (job, l.head.as_ref().map(covered)) {
        (Job::Album(_), Some((MusicItem::Album(a), c))) => {
            lib.keep_album(&crate::source::Covered::new(a, c), &l.tracks)
        }
        (Job::Playlist(_), Some((MusicItem::Playlist(p), c))) => {
            lib.keep_playlist(&crate::source::Covered::new(p, c), &l.tracks)
        }
        (Job::Artist(_), Some((MusicItem::Artist(a), c))) => {
            lib.keep_artist(&crate::source::Covered::new(a, c), &albums())
        }
        _ => Ok(()),
    }
}

impl Job {
    /// A server answer for this is worth keeping in the store.
    pub(super) fn run_keeps(&self) -> bool {
        match self {
            Job::Spoken(s) => super::spoken_lists::keeps(s),
            _ => matches!(self, Job::Album(_) | Job::Playlist(_) | Job::Artist(_)),
        }
    }
}
