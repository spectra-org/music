//! One music account's sync: the album listing (pages of `SYNC_PAGE`),
//! artists, playlists and genres in; then the tracks of albums that are
//! new or changed (all with `full`), of changed playlists, and the
//! starred tracks. The store is written step by step, so a sync cut short
//! keeps what it got (and fetches the rest next time).

use super::super::*;
use super::parallel::in_parallel;
use super::tracks::{Phase, fetch_albums};
use super::with_lib;
use crate::source::Album;

/// Returns the server's last scan (Navidrome `lastScan`), stored with
/// the sync's end.
pub(super) async fn sync_music(
    src: Arc<Scoped>,
    lib: Arc<Mutex<Library>>,
    full: bool,
    tx: UnboundedSender<Msg>,
) -> Result<Option<String>, Fail> {
    let account = src.account().to_string();
    let phase: Phase = {
        let (tx, account) = (tx.clone(), account.clone());
        Arc::new(move |phase: &'static str, done: usize, total: usize| {
            let _ = tx.send(Msg::AccountSync {
                account: account.clone(),
                phase,
                done: done as u32,
                total: total as u32,
            });
        })
    };
    phase("catalog", 0, 0);
    let last_scan = src.scan_status().await.ok().flatten();
    let mut albums: Vec<SyncAlbum> = Vec::new();
    let mut offset = 0;
    loop {
        let page = src.library_albums(offset, SYNC_PAGE).await?;
        let n = page.len() as u32;
        albums.extend(page);
        if n < SYNC_PAGE || albums.len() > 1_000_000 {
            break;
        }
        offset += SYNC_PAGE;
    }
    let artists = src.artists().await?;
    let playlists = src.library_playlists().await?;
    let genres = src.genres().await?;
    let heads: Vec<Album> = albums.iter().map(|a| a.album.clone()).collect();
    let acc = account.clone();
    let plan = with_lib(&lib, move |l| {
        l.put_genres(&acc, &genres)?;
        l.apply_catalog(&acc, &albums, &artists, &playlists, full)
    })
    .await?;
    let progress = {
        let (lib, tx) = (lib.clone(), tx.clone());
        move || {
            let s = lib.lock().unwrap_or_else(|e| e.into_inner()).stats();
            let _ = tx.send(Msg::SyncProgress(s));
        }
    };
    progress();
    fetch_albums(&src, &lib, &heads, plan.albums, &phase, &progress).await?;
    let total = plan.playlists.len();
    phase("playlists", 0, total);
    let got = in_parallel(plan.playlists, SYNC_JOBS, |id| {
        let src = src.clone();
        async move { src.playlist(&id).await }
    })
    .await;
    let mut lists = Vec::new();
    for r in got {
        match r.ok_or(Fail::Source(SourceError::Server))? {
            Ok(p) => lists.push(p),
            Err(SourceError::NotFound) => {}
            Err(e) => return Err(e.into()),
        }
    }
    with_lib(&lib, move |l| {
        for (head, tracks) in &lists {
            l.put_playlist(head, tracks)?;
        }
        Ok(())
    })
    .await?;
    phase("starred", 0, 0);
    if let Ok(Some(ids)) = src.starred_tracks().await {
        let acc = account.clone();
        with_lib(&lib, move |l| l.set_starred_tracks(&acc, &ids)).await?;
    }
    Ok(last_scan)
}
