//! The library store: lists answer offline from it; sync is incremental,
//! forced on demand and periodic.

use super::*;

/// After a sync the store answers, also with the server gone (offline
/// browse), and a restart answers from the stored copy before the network.
#[spectra_rt::test]
async fn lists_answer_from_the_store_offline() {
    let mut h = start(true);
    let i = h.synced().await;
    assert_eq!(
        (i.library.albums, i.library.artists, i.library.tracks),
        (1, 1, 3)
    );
    assert!(i.library.synced_at.is_some());
    *h.src.fail.lock().unwrap() = Some(SourceError::Network);
    let mut h = h.restart(config(true)).await;
    // Synced a moment ago: the stored copy is fine (no sync at start).
    let i = h
        .info(|i| i.status == "offline" && i.library.synced_at.is_some())
        .await;
    assert_eq!(i.library.status, "ok");
    assert_eq!(i.library.albums, 1, "the stored copy at once");
    let r = h.list("albums", None).await;
    assert!(r.ok, "{r:?}");
    assert_eq!(first_album(&r).id, "home:a1");
    let r = h.list("album", Some("a1")).await;
    assert_eq!(r.items.len(), 3, "tracks from the store");
    let r = h.list("search", None).await;
    assert_eq!(r.error.as_deref(), Some("bad_request"));
    let r = h
        .ask(MusicRequest::List(MusicListReq {
            req: "s".into(),
            kind: "search".into(),
            query: Some("TITLE t2".into()),
            ..Default::default()
        }))
        .await;
    let MusicReply::Result(r) = r else { panic!() };
    assert_eq!(r.items.len(), 1, "{r:?}");
    let home = h.list("home", None).await;
    assert!(home.ok && home.items.len() == 4);
    // A sync asked for now can't reach the server.
    let _ = h.act(action("sync")).await;
    h.info(|i| i.library.status == "offline").await;
    assert!(h.list("albums", None).await.ok, "still browses");
}

/// Incremental: an unchanged album is not fetched again, `sync` too
/// (spectra-music sync); a changed one is; `sync` with mode "full"
/// (`sync --full`) fetches everything.
#[spectra_rt::test]
async fn sync_is_incremental_and_forced_on_demand() {
    let mut h = start(true);
    h.synced().await;
    assert_eq!(h.src.album_calls.load(Ordering::Relaxed), 1);
    h.act(action("sync")).await.unwrap();
    h.info(|i| i.library.status == "syncing").await;
    h.synced().await;
    assert_eq!(h.src.listings.load(Ordering::Relaxed), 2);
    assert_eq!(h.src.album_calls.load(Ordering::Relaxed), 1, "unchanged");
    let mut full = action("sync");
    full.mode = Some("full".into());
    h.act(full).await.unwrap();
    h.info(|i| i.library.status == "syncing").await;
    h.synced().await;
    assert_eq!(h.src.album_calls.load(Ordering::Relaxed), 2, "full");
    *h.src.album_cover.lock().unwrap() = "al-a1_2".into();
    let mut h = h.restart(config(true)).await;
    h.synced().await;
    // Synced a moment ago: a restart answers from the store, no new sync.
    assert_eq!(h.src.listings.load(Ordering::Relaxed), 3);
    h.act(action("sync")).await.unwrap();
    h.info(|i| i.library.status == "syncing").await;
    h.synced().await;
    assert_eq!(h.src.album_calls.load(Ordering::Relaxed), 3);
    let r = h.list("album", Some("a1")).await;
    assert_eq!(r.items.len(), 3);
}

/// A day after the last full sync the next one is full again: what
/// change markers miss (a tag edit on an album without art) comes in.
#[spectra_rt::test]
async fn a_full_sync_once_a_day() {
    let mut h = start(true);
    h.synced().await;
    let sync = async |h: &mut H| {
        h.act(action("sync")).await.unwrap();
        h.info(|i| i.library.status == "syncing").await;
        h.synced().await;
    };
    h.clock.fetch_add(23 * 3600 * 1000, Ordering::Relaxed);
    sync(&mut h).await;
    assert_eq!(h.src.album_calls.load(Ordering::Relaxed), 1);
    h.clock.fetch_add(3600 * 1000, Ordering::Relaxed);
    sync(&mut h).await;
    assert_eq!(h.src.album_calls.load(Ordering::Relaxed), 2, "a day on");
    sync(&mut h).await;
    assert_eq!(h.src.album_calls.load(Ordering::Relaxed), 2);
}

#[spectra_rt::test(paused)]
async fn syncs_every_refresh_min() {
    let mut c = config(true);
    c.refresh_min = 60;
    let mut h = start_with(c, MprisMode::Off);
    h.synced().await;
    let t0 = spectra_rt::time::Instant::now();
    assert_eq!(h.src.listings.load(Ordering::Relaxed), 1);
    timeout(Duration::from_secs(7200), async {
        while h.src.listings.load(Ordering::Relaxed) < 2 {
            spectra_rt::time::sleep(Duration::from_secs(10)).await;
        }
    })
    .await
    .expect("a second sync");
    let took = t0.elapsed();
    assert!(
        took >= Duration::from_secs(3590) && took <= Duration::from_secs(3700),
        "{took:?}"
    );
}
