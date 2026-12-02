//! Authors, series, collections and playlists over a fake server: every
//! visible library asked, pages walked, places from `seriesName`, images
//! as covers, a hidden library left out.

use super::super::tests::server as base;
use super::*;
use crate::http::{Request, Response};
use crate::source::{Audiobooks, Covers};
use crate::tests::fake_net::{fake_transport, json};

fn mini(id: &str, series: &str, cover: bool, secs: u32) -> String {
    let c = if cover { r#""coverPath":"/c","# } else { "" };
    format!(
        r#"{{"id":"{id}","libraryId":"lb1","mediaType":"book","media":{{{c}"duration":{secs},
        "metadata":{{"title":"T {id}","authorName":"Ann","seriesName":"{series}"}}}}}}"#
    )
}

fn server(req: &Request) -> Response {
    let u = req.url.as_str();
    let path = u.split('?').next().unwrap_or("");
    let page = u
        .split(['?', '&'])
        .find_map(|p| p.strip_prefix("page="))
        .unwrap_or("0");
    match path {
        p if p.ends_with("/api/libraries/lb1/authors") => json(
            r#"{"authors":[{"id":"au1","name":"Ann","description":"<p>Writes &amp; reads</p>",
            "imagePath":"/m/au1.jpg","libraryId":"lb1","numBooks":3},
            {"id":"au2","name":"Bo","description":null,"imagePath":null,"libraryId":"lb1","numBooks":1}]}"#,
        ),
        p if p.ends_with("/api/libraries/lb2/authors") => json(r#"{"authors":[]}"#),
        p if p.ends_with("/api/libraries/lb1/series") && page == "0" => json(&format!(
            r#"{{"results":[{{"id":"se1","name":"Salt","description":"Sea",
            "books":[{},{},{}]}}],"total":1}}"#,
            mini("b1", "Salt #1", false, 10),
            mini("b2", "Other #4, Salt #2.5", true, 20),
            mini("b3", "Salt", true, 30)
        )),
        p if p.ends_with("/series") => json(r#"{"results":[],"total":0}"#),
        p if p.ends_with("/api/libraries/lb1/collections") && page == "0" => json(&format!(
            r#"{{"results":[{{"id":"co1","name":"Best","description":"Mine","books":[{},{}]}}],"total":1}}"#,
            mini("b3", "", true, 30),
            mini("b1", "", false, 10)
        )),
        p if p.ends_with("/collections") => json(r#"{"results":[],"total":0}"#),
        p if p.ends_with("/api/libraries/lp1/playlists") && page == "0" => json(
            r#"{"results":[{"id":"pl1","name":"Later","items":[
            {"libraryItemId":"s1","episodeId":"e2","libraryItem":{"id":"s1","media":{"coverPath":"/x"}}},
            {"libraryItemId":"s1","episodeId":"e1"}]}],"total":1}"#,
        ),
        p if p.ends_with("/playlists") => json(r#"{"results":[],"total":0}"#),
        p if p.ends_with("/api/authors/au1") => json(&format!(
            r#"{{"id":"au1","name":"Ann","description":"Hi","imagePath":"/m","libraryId":"lb1",
            "libraryItems":[{}]}}"#,
            mini("b1", "Salt #1", false, 10)
        )),
        p if p.ends_with("/api/authors/au9") => {
            json(r#"{"id":"au9","name":"Hid","libraryId":"lb2","libraryItems":[]}"#)
        }
        p if p.ends_with("/api/authors/au1/image") => Response {
            status: 200,
            content_type: Some("image/jpeg".into()),
            body: vec![7],
            ..Default::default()
        },
        _ => base(req),
    }
}

fn abs() -> (Abs, crate::tests::fake_net::Seen) {
    let (t, seen) = fake_transport(server);
    let a = Abs::new("https://abs.example.invalid", "fake-tok".into(), None, t).named("books");
    (a, seen)
}

#[spectra_rt::test]
async fn authors_with_description_and_image() {
    let (a, _) = abs();
    let v = a.authors().await.unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!((v[0].id.as_str(), v[0].name.as_str()), ("au1", "Ann"));
    assert_eq!(v[0].description.as_deref(), Some("Writes & reads"));
    assert_eq!(v[0].cover.as_deref(), Some("author-au1"));
    assert_eq!(v[0].books, 3);
    assert_eq!(
        (v[0].library.as_deref(), v[0].library_name.as_deref()),
        (Some("lb1"), Some("Books"))
    );
    assert_eq!(
        (v[1].cover.as_deref(), v[1].description.as_deref()),
        (None, None)
    );
    // The image is its cover.
    assert_eq!(a.cover("author-au1", 600).await.unwrap(), [7]);
}

#[spectra_rt::test]
async fn series_in_order_with_places() {
    let (a, seen) = abs();
    let v = a.series().await.unwrap();
    assert_eq!(v.len(), 1);
    let s = &v[0];
    assert_eq!((s.id.as_str(), s.name.as_str()), ("se1", "Salt"));
    assert_eq!(s.description.as_deref(), Some("Sea"));
    let e: Vec<(&str, Option<&str>)> = s
        .entries
        .iter()
        .map(|e| (e.book.as_str(), e.sequence.as_deref()))
        .collect();
    assert_eq!(e, [("b1", Some("1")), ("b2", Some("2.5")), ("b3", None)]);
    // The first book with a cover; every book's time.
    assert_eq!(s.cover.as_deref(), Some("b2"));
    assert_eq!((s.books, s.duration), (3, 60));
    // Paged.
    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .any(|r| r.url.contains("/lb1/series?limit=100&page=0"))
    );
}

#[test]
fn a_place_found_by_the_series_name() {
    let p = |s: &str, n: &str| map::place_in(s, n);
    assert_eq!(p("Salt #1", "Salt").as_deref(), Some("1"));
    assert_eq!(p("Other #4, Salt #2.5", "Salt").as_deref(), Some("2.5"));
    assert_eq!(
        p("Saltmarsh #1, Salt #Book 3", "Salt").as_deref(),
        Some("Book 3")
    );
    // A name with ", " or " #" in it.
    assert_eq!(
        p("Fire, Blood #2, Ice #1", "Fire, Blood").as_deref(),
        Some("2")
    );
    assert_eq!(p("Book #1 Club #3", "Book #1 Club").as_deref(), Some("3"));
    assert_eq!(p("Salt, Other #1", "Salt"), None);
    assert_eq!(p("Salt", "Salt"), None);
    assert_eq!(p("Pepper #1", "Salt"), None);
}

#[spectra_rt::test]
async fn collections_and_playlists() {
    let (a, _) = abs();
    let v = a.collections().await.unwrap();
    let c = v.iter().find(|c| c.id == "co1").unwrap();
    assert_eq!(
        (c.name.as_str(), c.description.as_deref()),
        ("Best", Some("Mine"))
    );
    assert_eq!(c.entries, ["b3", "b1"]);
    assert_eq!((c.media.as_str(), c.playlist), ("audiobook", false));
    assert_eq!(
        (c.cover.as_deref(), c.books, c.duration),
        (Some("b3"), 2, 40)
    );
    let p = v.iter().find(|c| c.id == "pl1").unwrap();
    assert!(p.playlist);
    assert_eq!(p.media, "podcast");
    assert_eq!(p.entries, ["s1~e2", "s1~e1"]);
    assert_eq!(p.cover.as_deref(), Some("s1"));
    assert_eq!(p.library_name.as_deref(), Some("Pods"));
}

#[spectra_rt::test]
async fn author_detail_from_the_server() {
    let (a, _) = abs();
    let (au, books) = a.author("au1").await.unwrap();
    assert_eq!(au.name, "Ann");
    assert_eq!(au.cover.as_deref(), Some("author-au1"));
    assert_eq!(books.len(), 1);
    assert_eq!(au.books, 1);
    assert_eq!(books[0].library_name.as_deref(), Some("Books"));
}

#[spectra_rt::test]
async fn hidden_libraries_are_left_out() {
    let (t, seen) = fake_transport(server);
    let a = Abs::new("https://abs.example.invalid", "fake-tok".into(), None, t)
        .named("books")
        .with_libraries(vec!["Books".into(), "Pods".into()], Vec::new());
    assert!(a.authors().await.unwrap().is_empty());
    assert!(a.series().await.unwrap().is_empty());
    assert!(a.collections().await.unwrap().is_empty());
    assert!(
        !seen
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.url.contains("/lb1/") || r.url.contains("/lp1/"))
    );
    // An author of a hidden library is not found.
    let (t, _) = fake_transport(server);
    let a = Abs::new("https://abs.example.invalid", "fake-tok".into(), None, t)
        .with_libraries(vec!["More".into()], Vec::new());
    assert!(matches!(a.author("au9").await, Err(SourceError::NotFound)));
}
