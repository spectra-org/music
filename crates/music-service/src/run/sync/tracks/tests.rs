use super::*;
use crate::source::fake::{Shelf, track};

struct Case {
    shelf: Arc<Shelf>,
    src: Arc<Scoped>,
    lib: Arc<Mutex<Library>>,
    heads: Vec<Album>,
}

/// `n` albums of one track each, listed and in the store's catalog.
async fn case(n: usize, edit: impl FnOnce(&mut Shelf)) -> Case {
    let names: Vec<(String, String)> = (0..n)
        .map(|i| (format!("a{i:02}"), format!("Album {i}")))
        .collect();
    let refs: Vec<(&str, &str)> = names
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let mut shelf = Shelf::with(&refs, "Ann");
    edit(&mut shelf);
    let shelf = Arc::new(shelf);
    let src = Arc::new(Scoped::new("h", shelf.clone()));
    let albums = src.library_albums(0, 1000).await.unwrap();
    let heads = albums.iter().map(|a| a.album.clone()).collect();
    let mut l = Library::memory();
    l.apply_catalog("h", &albums, &[], &[], true).unwrap();
    Case {
        shelf,
        src,
        lib: Arc::new(Mutex::new(l)),
        heads,
    }
}

impl Case {
    async fn fetch(&self, need: &[usize]) {
        let need = need.iter().map(|i| format!("h:a{i:02}")).collect();
        let phase: Phase = Arc::new(|_, _, _| {});
        fetch_albums(&self.src, &self.lib, &self.heads, need, &phase, &|| {})
            .await
            .unwrap();
    }

    fn asked(&self, what: &str) -> usize {
        let a = self.shelf.asked.lock().unwrap();
        a.iter().filter(|x| x.starts_with(what)).count()
    }

    fn tracks(&self) -> u32 {
        self.lib.lock().unwrap().stats().tracks
    }
}

#[spectra_rt::test]
async fn many_albums_come_in_a_few_big_pages() {
    let c = case(30, |_| {}).await;
    c.fetch(&(0..30).collect::<Vec<_>>()).await;
    assert_eq!((c.asked("tracks "), c.asked("album ")), (1, 0));
    assert_eq!(c.tracks(), 30);
}

#[spectra_rt::test]
async fn a_few_albums_come_one_by_one() {
    let c = case(30, |_| {}).await;
    c.fetch(&[3, 7]).await;
    assert_eq!((c.asked("tracks "), c.asked("album ")), (0, 2));
    assert_eq!(c.tracks(), 2);
}

#[spectra_rt::test]
async fn without_a_bulk_listing_every_album_alone() {
    let c = case(30, |s| s.bulk = false).await;
    c.fetch(&(0..30).collect::<Vec<_>>()).await;
    assert_eq!((c.asked("tracks "), c.asked("album ")), (1, 30));
    assert_eq!(c.tracks(), 30);
}

#[spectra_rt::test]
async fn an_album_short_in_the_bulk_listing_is_fetched_alone() {
    // a05's second track is missing from the bulk pages (a search index
    // behind), its listing says two: asked by itself.
    let c = case(30, |s| s.albums[5].item.songs = 2).await;
    c.fetch(&(0..30).collect::<Vec<_>>()).await;
    assert_eq!((c.asked("tracks "), c.asked("album ")), (1, 1));
    assert_eq!(c.tracks(), 30);
}

#[spectra_rt::test]
async fn pages_go_on_past_the_listing_count() {
    // The listing counts 30 songs, the server has 1030 (added since).
    let c = case(30, |s| {
        for i in 0..1000 {
            s.tracks.push(track(&format!("x{i}"), "a00", "ar1"));
        }
    })
    .await;
    c.fetch(&(1..30).collect::<Vec<_>>()).await;
    assert_eq!(c.asked("tracks "), 3, "0, then 500 and 1000");
    assert_eq!(c.tracks(), 29);
}

#[test]
fn bulk_only_when_it_saves_requests() {
    assert!(!bulk(1, 3));
    assert!(bulk(3, 3));
    assert!(!bulk(28, 6800), "14 pages");
    assert!(bulk(29, 6800));
}
