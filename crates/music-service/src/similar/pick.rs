//! Choosing from candidates: no duplicates, nothing excluded (played
//! recently, skipped twice, already queued), and no artist twice in a row.

use std::collections::HashSet;

use crate::source::Track;

/// A small seeded random source (xorshift64).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// From the system's random source.
    pub fn seeded() -> Self {
        let mut b = [0u8; 8];
        let _ = getrandom::fill(&mut b);
        Self::new(u64::from_le_bytes(b))
    }

    pub fn draw(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.draw() % n as u64) as usize
        }
    }
}

/// Up to `n` of `candidates` in their order, skipping `exclude` and
/// repeats; never the same artist twice in a row (`after`: the artist
/// before the first). Only when that leaves nothing at all, the first
/// allowed candidate is taken anyway (autoplay never dead-ends on a
/// one-artist library).
pub fn pick(
    candidates: Vec<Track>,
    exclude: &HashSet<String>,
    after: Option<&str>,
    n: usize,
) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut pool: Vec<Track> = candidates
        .into_iter()
        .filter(|t| !exclude.contains(&t.item.id) && seen.insert(t.item.id.clone()))
        .collect();
    let mut out: Vec<Track> = Vec::new();
    let mut last = after.map(str::to_string);
    while out.len() < n {
        let at = pool
            .iter()
            .position(|t| last.as_deref() != Some(t.item.artist.as_str()));
        let Some(at) = at else { break };
        let t = pool.remove(at);
        last = Some(t.item.artist.clone());
        out.push(t);
    }
    if out.is_empty() && n > 0 && !pool.is_empty() {
        out.push(pool.remove(0));
    }
    out
}
