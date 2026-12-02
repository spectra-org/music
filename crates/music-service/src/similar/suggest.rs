//! Suggestions: the source's similar songs for every seed (in turns,
//! so each seed has a say), then the store's fallbacks (the seeds' genres,
//! their decade, any track), then the server's random songs (before the
//! first sync), chosen by `pick`.

use std::collections::HashSet;
use std::sync::Mutex;

use super::Catalog;
use super::{Rng, Seed, SimilarSource, pick};
use crate::library::Library;
use crate::source::{AlbumSort, Track};

/// What to suggest for.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    /// Most recent first.
    pub seeds: Vec<Seed>,
    /// Never suggested: played recently, skipped twice, already queued.
    pub exclude: HashSet<String>,
    /// The artist the suggestions follow (not repeated first).
    pub after: Option<String>,
    pub count: usize,
}

pub async fn suggest(
    sim: Option<&dyn SimilarSource>,
    src: Option<&dyn Catalog>,
    lib: &Mutex<Library>,
    ask: &Ask,
    rng: &mut Rng,
) -> Vec<Track> {
    if ask.count == 0 {
        return Vec::new();
    }
    let per = (ask.count * 3).max(20) as u32;
    let mut lists = Vec::new();
    if let Some(sim) = sim {
        for s in &ask.seeds {
            if let Ok(l) = sim.similar(s, per).await {
                lists.push(l);
            }
        }
    }
    let mut all = interleave(lists);
    let enough = |all: &Vec<Track>| {
        pick(all.clone(), &ask.exclude, ask.after.as_deref(), ask.count).len() >= ask.count
    };
    if !enough(&all) {
        all.extend(local(lib, ask, per, rng));
    }
    if !enough(&all)
        && let Some(src) = src
        && let Ok(r) = src.songs(AlbumSort::Random, 0, per).await
    {
        all.extend(r);
    }
    pick(all, &ask.exclude, ask.after.as_deref(), ask.count)
}

/// The store's fallbacks in order: the seeds' genres, their decade, any.
fn local(lib: &Mutex<Library>, ask: &Ask, n: u32, rng: &mut Rng) -> Vec<Track> {
    let lib = lib.lock().unwrap_or_else(|e| e.into_inner());
    let albums: Vec<String> = ask
        .seeds
        .iter()
        .filter_map(|s| s.album_id().map(str::to_string))
        .collect();
    let artists: Vec<String> = ask
        .seeds
        .iter()
        .filter_map(|s| s.artist_id().map(str::to_string))
        .collect();
    let genres = lib.genres_of(&albums, &artists);
    let mut out = lib.tracks_in_genres(&genres, n, rng.draw());
    let year = ask.seeds.iter().find_map(|s| match s {
        Seed::Track(t) => t.year,
        _ => None,
    });
    if let Some(y) = year {
        let from = y / 10 * 10;
        out.extend(lib.tracks_in_years(from, from + 9, n, rng.draw()));
    }
    out.extend(lib.songs(AlbumSort::Random, 0, n, rng.draw()));
    out
}

/// One from each list in turn.
fn interleave(lists: Vec<Vec<Track>>) -> Vec<Track> {
    let mut its: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut out = Vec::new();
    loop {
        let mut any = false;
        for it in &mut its {
            if let Some(t) = it.next() {
                out.push(t);
                any = true;
            }
        }
        if !any {
            return out;
        }
    }
}
