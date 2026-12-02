//! One podcast and audiobook account's sync: every book (in pages),
//! the shows (only those whose change marker moved are fetched with their
//! episodes, all with `full`), every item's progress; the store written
//! step by step like the music sync.

use super::super::*;
use super::parallel::in_parallel;
use super::with_lib;
use crate::source::{Audiobooks, Podcasts, Progress};

/// No last scan to store (the music sync's return).
pub(super) async fn sync_spoken(
    src: Arc<Scoped>,
    lib: Arc<Mutex<Library>>,
    full: bool,
) -> Result<Option<String>, Fail> {
    let account = src.account().to_string();
    // Items synced now: progress of others (a hidden library's) stays out.
    let mut known = std::collections::HashSet::new();
    if src.audiobooks().is_some() {
        let mut all = Vec::new();
        let mut offset = 0;
        loop {
            let page = src.books(offset, SYNC_PAGE).await?;
            let n = page.len() as u32;
            all.extend(page);
            if n < SYNC_PAGE || all.len() > 1_000_000 {
                break;
            }
            offset += SYNC_PAGE;
        }
        known.extend(all.iter().map(|b| b.id.clone()));
        let acc = account.clone();
        with_lib(&lib, move |l| l.put_books(&acc, &all)).await?;
        // Authors, series, collections: whole listings each time (ABS
        // has no "changed since"), side by side; one the server can't
        // answer is left empty (the books' names stand in), a lost
        // connection fails the sync.
        let (a, s, c) = (src.clone(), src.clone(), src.clone());
        let authors = spectra_rt::spawn(async move { a.authors().await });
        let series = spectra_rt::spawn(async move { s.series().await });
        let colls = spectra_rt::spawn(async move { c.collections().await });
        let died = || Fail::Source(SourceError::Server);
        let authors = soft(&account, "authors", authors.await.map_err(|_| died())?)?;
        let series = soft(&account, "series", series.await.map_err(|_| died())?)?;
        let colls = soft(&account, "collections", colls.await.map_err(|_| died())?)?;
        let acc = account.clone();
        with_lib(&lib, move |l| l.put_groups(&acc, &authors, &series, &colls)).await?;
    }
    if src.podcasts().is_some() {
        let listed = src.library_shows().await?;
        let ls = listed.clone();
        let want = with_lib(&lib, move |l| l.shows_to_fetch(&ls, full)).await?;
        let got = in_parallel(want, SYNC_JOBS, |id| {
            let src = src.clone();
            async move { src.show(&id).await }
        })
        .await;
        let mut fetched = Vec::new();
        for r in got {
            match r.ok_or(Fail::Source(SourceError::Server))? {
                Ok(x) => fetched.push(x),
                // Gone since the listing.
                Err(SourceError::NotFound) => {}
                Err(e) => return Err(e.into()),
            }
        }
        let acc = account.clone();
        let ids = with_lib(&lib, move |l| {
            l.put_synced_shows(&acc, &listed, &fetched)?;
            l.episode_ids(&acc)
        })
        .await?;
        known.extend(ids);
    }
    if src.progress().is_some() {
        let mut p = src.all().await?;
        p.retain(|(id, _)| known.contains(id));
        let acc = account.clone();
        with_lib(&lib, move |l| l.put_progress(&acc, &p)).await?;
    }
    Ok(None)
}

/// A group listing: a server refusal or an odd reply is none (logged, no
/// names), a lost connection or login fails the sync.
fn soft<T>(account: &str, what: &str, r: Result<Vec<T>, SourceError>) -> Result<Vec<T>, Fail> {
    match r {
        Ok(v) => Ok(v),
        Err(
            e @ (SourceError::NotFound
            | SourceError::BadReply
            | SourceError::Server
            | SourceError::Unsupported),
        ) => {
            eprintln!("music: {account}: {what} not loaded ({})", e.kind());
            Ok(Vec::new())
        }
        Err(e) => Err(e.into()),
    }
}
