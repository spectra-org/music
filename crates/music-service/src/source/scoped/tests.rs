//! `Scoped`: ids out get the account, ids in lose it; parts only
//! where the inner provider has them.

use std::sync::Arc;

use super::Scoped;
use crate::source::fake::Shelf;
use crate::source::{MusicLibrary, Provider, StarKind, Stars, Streams};

#[spectra_rt::test]
async fn ids_out_are_scoped_and_ids_in_are_not() {
    let inner = Arc::new(Shelf::with(&[("a1", "One")], "Ann"));
    let s = Scoped::new("home", inner.clone());
    assert_eq!(s.identity().account, "home");
    let (a, t) = s.album("home:a1").await.unwrap();
    assert_eq!(a.item.id, "home:a1");
    assert_eq!(a.item.account, "home");
    assert_eq!(a.item.artist_id.as_deref(), Some("home:ar1"));
    assert_eq!(a.cover.as_deref(), Some("home:al-a1"));
    assert_eq!(t[0].item.id, "home:t-a1");
    assert_eq!(t[0].item.album_id.as_deref(), Some("home:a1"));
    assert_eq!(t[0].cover.as_deref(), Some("home:al-a1"));
    // The server saw its own id.
    assert_eq!(inner.asked.lock().unwrap().as_slice(), ["album a1"]);
    // An unscoped id goes in as it is.
    s.track("t-a1").await.unwrap();
    s.star("home:t-a1", StarKind::Track, true).await.unwrap();
    assert_eq!(inner.stars.lock().unwrap().as_slice(), ["t-a1"]);
    assert_eq!(s.stream_url("home:t-a1"), "https://Ann/stream?id=t-a1");
    let starred = s.starred_tracks().await.unwrap().unwrap();
    assert_eq!(starred, ["home:t-a1"]);
}

#[test]
fn only_the_inner_parts() {
    let s = Scoped::new("home", Arc::new(Shelf::with(&[], "x")));
    assert!(s.music().is_some() && s.stars().is_some() && s.streams().is_some());
    assert!(s.lyrics().is_none() && s.similar().is_none() && s.covers().is_none());
    assert!(s.podcasts().is_none() && s.audiobooks().is_none() && s.progress().is_none());
}
