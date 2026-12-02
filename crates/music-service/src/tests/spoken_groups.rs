//! Authors, series and collections end to end: an
//! Audiobookshelf account synced with its
//! authors (one with an image), a series and a collection; the lists, the
//! details by id and by name, the author's image fetched as a cover, the
//! count in `state.music.spoken`.

use spectra_music_core::model::MusicListReq;

use super::spoken::{ids, start_abs_on};
use super::*;
use crate::http::{Request, Response};

fn mini(id: &str, series: &str) -> String {
    format!(
        r#"{{"id":"{id}","libraryId":"lb1","mediaType":"book","media":{{"duration":10,
        "metadata":{{"title":"T","seriesName":"{series}"}}}}}}"#
    )
}

fn server(req: &Request) -> Response {
    let path = req.url.split('?').next().unwrap_or("");
    let first = req.url.contains("page=0");
    match path {
        p if p.ends_with("/api/libraries/lb1/authors") => json(
            r#"{"authors":[{"id":"au1","name":"A One","description":"<i>Bio</i>","imagePath":"/m/a.jpg","numBooks":3},
            {"id":"au2","name":"B Two","numBooks":3}]}"#,
        ),
        p if p.ends_with("/api/libraries/lb2/authors") => json(r#"{"authors":[]}"#),
        p if p.ends_with("/api/libraries/lb1/series") && first => json(&format!(
            r#"{{"results":[{{"id":"se1","name":"Salt","books":[{},{}]}}],"total":1}}"#,
            mini("b2", "Salt #1"),
            mini("b1", "Salt #2")
        )),
        p if p.ends_with("/api/libraries/lb1/collections") && first => json(&format!(
            r#"{{"results":[{{"id":"co1","name":"Best","books":[{},{}]}}],"total":1}}"#,
            mini("b3", ""),
            mini("b1", "")
        )),
        p if p.ends_with("/series") || p.ends_with("/collections") || p.ends_with("/playlists") => {
            json(r#"{"results":[],"total":0}"#)
        }
        p if p.ends_with("/api/authors/au1/image") => Response {
            status: 200,
            content_type: Some("image/jpeg".into()),
            body: vec![0xff, 0xd8, 0xff, 0xe0, 0, 0x10, b'J', b'F', b'I', b'F', 0],
            ..Default::default()
        },
        _ => crate::audiobookshelf::tests::server(req),
    }
}

impl H {
    async fn list_by(&mut self, kind: &str, f: impl FnOnce(&mut MusicListReq)) -> MusicResult {
        let mut q = MusicListReq {
            req: "g".into(),
            kind: kind.into(),
            ..Default::default()
        };
        f(&mut q);
        match self.ask(MusicRequest::List(q)).await {
            MusicReply::Result(r) => r,
            other => panic!("{other:?}"),
        }
    }
}

#[spectra_rt::test(paused)]
async fn authors_series_and_collections() {
    let (mut h, seen) = start_abs_on(server, Vec::new(), Vec::new());
    h.synced().await;
    let i = h.info(|i| i.spoken.books == 4).await;
    assert_eq!(i.spoken.collections, 1);

    let r = h.list("book_authors", None).await;
    assert_eq!(ids(&r), ["abs:au1", "abs:au2"]);
    let Some(MusicEntry::Item(MusicItem::Author(a))) = r.items.first() else {
        panic!("{r:?}")
    };
    assert_eq!((a.name.as_str(), a.books), ("A One", 3));
    assert_eq!(a.description.as_deref(), Some("Bio"));
    // Its image is fetched like any cover.
    h.wait_for("author image", |_| {
        seen.lock()
            .unwrap()
            .iter()
            .any(|r| r.url.contains("/api/authors/au1/image"))
    })
    .await;

    let r = h.list("book_series", None).await;
    let Some(MusicEntry::Item(MusicItem::Series(s))) = r.items.first() else {
        panic!("{r:?}")
    };
    assert_eq!((s.id.as_str(), s.books, s.finished), ("abs:se1", 2, 0));
    let r = h.list("series", Some("abs:se1")).await;
    assert_eq!(ids(&r), ["abs:b2", "abs:b1"]);
    let Some(MusicEntry::Item(MusicItem::Book(b))) = r.items.first() else {
        panic!()
    };
    assert_eq!(b.series_pos.as_deref(), Some("1"));
    let r = h
        .list_by("series", |q| q.series = Some("Salt".into()))
        .await;
    assert!(matches!(&r.head, Some(MusicItem::Series(s)) if s.id == "abs:se1"));

    // An author: its books, then the series they are in.
    let r = h.list("author", Some("abs:au1")).await;
    assert!(matches!(&r.head, Some(MusicItem::Author(a)) if a.name == "A One"));
    assert_eq!(ids(&r), ["abs:b1", "abs:b2", "abs:b3", "abs:se1"]);
    let r = h
        .list_by("author", |q| q.author = Some("B Two".into()))
        .await;
    assert!(matches!(&r.head, Some(MusicItem::Author(a)) if a.id == "abs:au2"));

    let r = h.list("book_collections", None).await;
    assert_eq!(ids(&r), ["abs:co1"]);
    let r = h.list("collection", Some("abs:co1")).await;
    assert_eq!(ids(&r), ["abs:b3", "abs:b1"]);

    let r = h.list("series", Some("abs:nope")).await;
    assert_eq!((r.ok, r.error.as_deref()), (false, Some("not_found")));
    let r = h
        .list_by("book_collections", |q| q.media = Some("music".into()))
        .await;
    assert_eq!(r.error.as_deref(), Some("bad_request"));
}
