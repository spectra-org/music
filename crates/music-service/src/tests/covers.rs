//! Covers: unusable ones are none and not fetched again, kept across
//! restarts, failed fetches back off.

use super::*;

#[spectra_rt::test]
async fn unusable_covers_are_none_and_not_fetched_again() {
    let mut h = start(true);
    h.ready().await;
    let fetched = |h: &H| {
        h.src
            .covers
            .lock()
            .unwrap()
            .iter()
            .filter(|c| *c == "ar-webp")
            .count()
    };
    h.list("artists", None).await;
    timeout(WAIT, async {
        while fetched(&h) == 0 {
            spectra_rt::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    let r = h.list("artists", None).await;
    let MusicEntry::Item(MusicItem::Artist(a)) = &r.items[0] else {
        panic!("{r:?}")
    };
    assert_eq!(a.cover, None);
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(fetched(&h), 1, "fetched once");
    while let Ok(e) = h.rx.try_recv() {
        assert!(!matches!(e, Event::MusicCover(_)), "no push for a WebP");
    }
}

/// A WebP (no usable cover) is remembered on disk, so a config reload
/// or restart doesn't fetch it again; a JPEG is kept on disk too.
#[spectra_rt::test]
async fn covers_fetched_once_across_restarts() {
    let mut h = start(true);
    h.synced().await;
    h.list("artists", None).await;
    h.list("albums", None).await;
    h.wait_for("both covers", |h| {
        h.cover_fetches("ar-webp") == 1 && h.cover_fetches("al-a1") == 1
    })
    .await;
    let mut h = h.restart(config(true)).await;
    h.synced().await;
    let r = h.list("albums", None).await;
    assert!(first_album(&r).cover.is_some(), "on disk: the path at once");
    h.list("artists", None).await;
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.cover_fetches("ar-webp"), 1, "a WebP is not fetched again");
    assert_eq!(h.cover_fetches("al-a1"), 1, "a JPEG is not fetched again");
}

/// A failed fetch is not retried on the very next reply (nor for the
/// playing track on every state publish), only after a while.
#[spectra_rt::test]
async fn failed_covers_back_off() {
    let mut h = start(true);
    *h.src.cover_fail.lock().unwrap() = true;
    h.synced().await;
    h.list("albums", None).await;
    h.wait_for("a try", |h| h.cover_fetches("al-a1") >= 1).await;
    for _ in 0..3 {
        spectra_rt::time::sleep(Duration::from_millis(30)).await;
        h.list("albums", None).await;
    }
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.cover_fetches("al-a1"), 1, "not retried at once");
}
