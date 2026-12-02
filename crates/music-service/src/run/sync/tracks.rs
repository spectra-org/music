//! The tracks of the albums a sync needs. A few: one call per album
//! (`library_album`, `SYNC_JOBS` at once). Many (a first or full sync, a
//! rescan that touched most albums): the whole library in big pages
//! (`library_tracks`, Symfonium's way: ~14 requests for 7000 tracks
//! instead of one per album), grouped by album; an album whose count does
//! not match its listing is fetched alone. Written in batches, one
//! transaction each.

use std::collections::HashMap;

use spectra_music_core::model::sort_by_disc;

use super::super::*;
use super::parallel::in_parallel;
use super::with_lib;
use crate::source::{Album, SyncTrack};

/// A sync's phase and progress (`phase`, done, total).
pub(super) type Phase = Arc<dyn Fn(&'static str, usize, usize) + Send + Sync>;

/// Tracks per bulk page.
const BULK_PAGE: u32 = 500;
/// Albums written per transaction.
const BATCH: usize = 64;

/// Whether `need` albums are cheaper in bulk: per-album calls would be
/// more than twice the pages of the whole library.
fn bulk(need: usize, songs: u64) -> bool {
    let pages = songs.div_ceil(BULK_PAGE as u64).max(1);
    need as u64 > 2 * pages
}

pub(super) async fn fetch_albums(
    src: &Arc<Scoped>,
    lib: &Arc<Mutex<Library>>,
    heads: &[Album],
    need: Vec<String>,
    phase: &Phase,
    progress: &(impl Fn() + Send + Sync),
) -> Result<(), Fail> {
    if need.is_empty() {
        return Ok(());
    }
    let total = need.len();
    let songs: u64 = heads.iter().map(|h| h.item.songs as u64).sum();
    let rest = if bulk(total, songs) {
        phase("albums", 0, total);
        let by_id: HashMap<&str, &Album> = heads.iter().map(|h| (h.item.id.as_str(), h)).collect();
        match all_tracks(src, songs).await? {
            Some(tracks) => {
                let (done, rest) = group(tracks, &need, &by_id);
                let n = done.len();
                for batch in done.chunks(BATCH) {
                    let batch = batch.to_vec();
                    with_lib(lib, move |l| l.put_albums(&batch)).await?;
                    progress();
                }
                phase("albums", n, total);
                if !rest.is_empty() {
                    eprintln!(
                        "music: sync of {}: {} albums not complete in the bulk listing; fetched one by one",
                        src.account(),
                        rest.len()
                    );
                }
                rest
            }
            None => need,
        }
    } else {
        need
    };
    one_by_one(src, lib, rest, total, phase, progress).await
}

/// Every track in pages, `SYNC_JOBS` pages at once; `None`: the server
/// can't list them (or lists none of a library that has songs).
async fn all_tracks(src: &Arc<Scoped>, songs: u64) -> Result<Option<Vec<SyncTrack>>, Fail> {
    let pages = songs.div_ceil(BULK_PAGE as u64).max(1) as u32;
    let got = in_parallel((0..pages).collect(), SYNC_JOBS, |p| {
        let src = src.clone();
        async move { src.library_tracks(p * BULK_PAGE, BULK_PAGE).await }
    })
    .await;
    let mut out = Vec::new();
    let mut last = 0;
    for r in got {
        match r.ok_or(Fail::Source(SourceError::Server))? {
            Ok(t) => {
                last = t.len();
                out.extend(t);
            }
            Err(SourceError::Unsupported | SourceError::BadReply | SourceError::NotFound) => {
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        }
    }
    // More than the listing said (added since): on until a short page.
    let mut offset = pages * BULK_PAGE;
    while last == BULK_PAGE as usize && out.len() < 2_000_000 {
        let t = src.library_tracks(offset, BULK_PAGE).await?;
        last = t.len();
        out.extend(t);
        offset += BULK_PAGE;
    }
    Ok((!out.is_empty() || songs == 0).then_some(out))
}

/// The needed albums whose tracks all came (by the listing's count),
/// sorted by disc and number, with the album's cover; and the rest.
fn group(
    tracks: Vec<SyncTrack>,
    need: &[String],
    heads: &HashMap<&str, &Album>,
) -> (Vec<(Album, Vec<SyncTrack>)>, Vec<String>) {
    let mut by_album: HashMap<String, Vec<SyncTrack>> = HashMap::new();
    for t in tracks {
        if let Some(a) = t.track.item.album_id.clone() {
            by_album.entry(a).or_default().push(t);
        }
    }
    let (mut done, mut rest) = (Vec::new(), Vec::new());
    for id in need {
        let head = heads.get(id.as_str());
        match (head, by_album.remove(id)) {
            (Some(h), Some(mut t)) if t.len() == h.item.songs as usize => {
                sort_by_disc(&mut t, |s| &s.track.item);
                if h.cover.is_some() {
                    for s in &mut t {
                        s.track.cover = h.cover.clone();
                    }
                }
                done.push(((*h).clone(), t));
            }
            (Some(h), None) if h.item.songs == 0 => done.push(((*h).clone(), Vec::new())),
            _ => rest.push(id.clone()),
        }
    }
    (done, rest)
}

/// `library_album` per album, `SYNC_JOBS` at once, written per batch.
async fn one_by_one(
    src: &Arc<Scoped>,
    lib: &Arc<Mutex<Library>>,
    ids: Vec<String>,
    total: usize,
    phase: &Phase,
    progress: &(impl Fn() + Send + Sync),
) -> Result<(), Fail> {
    let mut done = total - ids.len();
    phase("albums", done, total);
    for chunk in ids.chunks(BATCH) {
        let got = in_parallel(chunk.to_vec(), SYNC_JOBS, |id| {
            let src = src.clone();
            async move { src.library_album(&id).await }
        })
        .await;
        let mut batch = Vec::new();
        for r in got {
            match r.ok_or(Fail::Source(SourceError::Server))? {
                Ok(a) => batch.push(a),
                // Gone since the listing: the next sync drops it.
                Err(SourceError::NotFound) => {}
                Err(e) => return Err(e.into()),
            }
        }
        with_lib(lib, move |l| l.put_albums(&batch)).await?;
        progress();
        done += chunk.len();
        phase("albums", done, total);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
