//! `Fleet`: two accounts merged, calls routed by id, failures of one
//! account leave the other's answers.

use std::sync::Arc;

use super::Fleet;
use crate::source::fake::Shelf;
use crate::source::{AlbumSort, MusicLibrary, Scoped, SourceError, StarKind, Stars, Streams};

fn two(work_offline: bool) -> (Fleet, Arc<Shelf>, Arc<Shelf>) {
    let home = Arc::new(Shelf::with(&[("a1", "Alpha"), ("a2", "Gamma")], "Ann"));
    let mut w = Shelf::with(&[("a1", "Beta")], "Bob");
    w.offline = work_offline;
    w.proxy = Some("Basic d29yaw==".into());
    let work = Arc::new(w);
    let f = Fleet::new(vec![
        Arc::new(Scoped::new("home", home.clone())),
        Arc::new(Scoped::new("work", work.clone())),
    ]);
    (f, home, work)
}

fn ids<T>(v: &[crate::source::Covered<T>], id: fn(&T) -> &str) -> Vec<String> {
    v.iter().map(|c| id(&c.item).to_string()).collect()
}

#[spectra_rt::test]
async fn lists_merge_every_account() {
    let (f, _, _) = two(false);
    let a = f.albums(AlbumSort::Newest, 0, 10).await.unwrap();
    // Round robin: both accounts on the first page; the same server id
    // twice is two albums.
    assert_eq!(ids(&a, |m| &m.id), ["home:a1", "work:a1", "home:a2"]);
    let ar = f.artists().await.unwrap();
    assert_eq!(ids(&ar, |m| &m.name), ["Ann", "Bob"]);
    let s = f.search("x", 5).await.unwrap();
    assert_eq!(s.albums.len(), 3);
    assert_eq!(s.tracks[1].item.account, "work");
    // A genre is a name: one, counts summed.
    let g = f.genres().await.unwrap();
    assert_eq!((g.len(), g[0].albums), (1, 3));
    let st = f.starred_tracks().await.unwrap().unwrap();
    assert_eq!(st, ["home:t-a1", "work:t-a1"]);
    // One account's view.
    let w = f
        .only(Some("work"))
        .albums(AlbumSort::Newest, 0, 10)
        .await
        .unwrap();
    assert_eq!(ids(&w, |m| &m.id), ["work:a1"]);
}

#[spectra_rt::test]
async fn calls_go_to_the_owning_account() {
    let (f, home, work) = two(false);
    let (a, _) = f.album("work:a1").await.unwrap();
    assert_eq!(a.item.name, "Beta");
    // Unscoped: the default (first) account's.
    let (a, _) = f.album("a1").await.unwrap();
    assert_eq!(a.item.name, "Alpha");
    f.star("work:t-a1", StarKind::Track, true).await.unwrap();
    assert!(home.stars.lock().unwrap().is_empty());
    assert_eq!(work.stars.lock().unwrap().as_slice(), ["t-a1"]);
    assert_eq!(f.stream_url("work:t-a1"), "https://Bob/stream?id=t-a1");
    assert_eq!(
        f.headers_for("work:t-a1"),
        ["Authorization: Basic d29yaw=="]
    );
    assert!(f.headers_for("home:t-a1").is_empty());
}

#[spectra_rt::test]
async fn an_offline_account_leaves_the_others() {
    let (f, _, _) = two(true);
    let a = f.albums(AlbumSort::Newest, 0, 10).await.unwrap();
    assert_eq!(ids(&a, |m| &m.id), ["home:a1", "home:a2"]);
    assert_eq!(f.album("work:a1").await.unwrap_err(), SourceError::Network);
    let only = f.only(Some("work"));
    assert_eq!(
        only.albums(AlbumSort::Newest, 0, 10).await.unwrap_err(),
        SourceError::Network
    );
    assert!(
        f.only(Some("nope"))
            .albums(AlbumSort::Newest, 0, 1)
            .await
            .unwrap()
            .is_empty()
    );
}
