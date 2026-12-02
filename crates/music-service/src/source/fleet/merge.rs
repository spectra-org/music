//! Merging lists across providers: round robin, so every account shows on
//! the first page; failures dropped while some answer.

use crate::source::{Res, SourceError};

/// Every list's first item, then every second, …
pub fn interleave<T>(lists: Vec<Vec<T>>) -> Vec<T> {
    let mut its: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut out = Vec::new();
    loop {
        let mut any = false;
        for it in &mut its {
            if let Some(x) = it.next() {
                out.push(x);
                any = true;
            }
        }
        if !any {
            return out;
        }
    }
}

/// The answers of every provider: the ones that came, unless none did.
pub fn gather<T>(results: Vec<Res<T>>) -> Res<Vec<T>> {
    let mut ok = Vec::new();
    let mut first: Option<SourceError> = None;
    let n = results.len();
    for r in results {
        match r {
            Ok(v) => ok.push(v),
            Err(e) => {
                first.get_or_insert(e);
            }
        }
    }
    match first {
        Some(e) if ok.is_empty() && n > 0 => Err(e),
        _ => Ok(ok),
    }
}

/// Duplicate folding across providers (planned: by MusicBrainz id, else
/// artist + title + duration; off by default). Keeps everything for now.
pub fn fold<T>(items: Vec<T>) -> Vec<T> {
    items
}
