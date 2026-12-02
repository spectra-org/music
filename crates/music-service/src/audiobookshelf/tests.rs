//! The Audiobookshelf adapter over a fake transport: auth (Bearer, or a
//! proxy's Basic with `token=`), libraries walked, books, shows and
//! episodes mapped, sessions opened, synced and closed, plain progress,
//! covers, errors.

use std::sync::Arc;

use spectra_music_core::model::MediaProgress;

use super::*;
use crate::http::{Request, Response};
use crate::tests::fake_net::{Seen, fake_transport, json};

const LIBS: &str = r#"{"libraries":[
  {"id":"lb1","name":"Books","mediaType":"book"},
  {"id":"lp1","name":"Pods","mediaType":"podcast"},
  {"id":"lb2","name":"More","mediaType":"book"}]}"#;

fn book_json(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","mediaType":"book","addedAt":5,"media":{{"coverPath":"/c.jpg","duration":3600.4,
        "metadata":{{"title":"T {id}","authorName":"A One, B Two","narratorName":"N","seriesName":"Salt #2",
        "description":"<p>Hi &amp; bye</p>","publishedYear":"2024"}}}}}}"#
    )
}

fn page(ids: &[&str], total: u32) -> Response {
    let items: Vec<String> = ids.iter().map(|i| book_json(i)).collect();
    json(&format!(
        r#"{{"results":[{}],"total":{total}}}"#,
        items.join(",")
    ))
}

/// lb1 holds b1-b3, lb2 b4.
pub(crate) fn server(req: &Request) -> Response {
    let u = req.url.as_str();
    let path = u.split('?').next().unwrap_or("");
    let q = |k: &str| {
        u.split(['?', '&'])
            .find_map(|p| p.strip_prefix(&format!("{k}=")))
            .unwrap_or("")
            .to_string()
    };
    match path {
        p if p.ends_with("/api/libraries") => json(LIBS),
        p if p.ends_with("/api/libraries/lb1/items") => {
            let all = ["b1", "b2", "b3"];
            let (l, pg): (usize, usize) = (q("limit").parse().unwrap(), q("page").parse().unwrap());
            let s: Vec<&str> = all.iter().skip(l * pg).take(l).copied().collect();
            page(&s, 3)
        }
        p if p.ends_with("/api/libraries/lp1/items") => json(
            r#"{"results":[{"id":"s1","mediaType":"podcast","updatedAt":5,"media":{"coverPath":"/x","numEpisodes":2,
            "metadata":{"title":"Show","author":"Host"}}}],"total":1}"#,
        ),
        p if p.ends_with("/api/libraries/lb2/items") => {
            let pg: usize = q("page").parse().unwrap();
            if pg == 0 {
                page(&["b4"], 1)
            } else {
                page(&[], 1)
            }
        }
        p if p.ends_with("/api/items/b1") => json(
            r#"{"id":"b1","libraryId":"lb1","mediaType":"book","media":{"duration":100,"coverPath":"/x",
            "chapters":[{"start":0,"end":40,"title":"One"},{"start":40,"end":100,"title":"Two"}],
            "metadata":{"title":"Book","authors":[{"name":"Ann"}],"narrators":["Ned"],
            "series":[{"name":"Salt","sequence":"1"}]}}}"#,
        ),
        p if p.ends_with("/api/items/s1") => json(
            r#"{"id":"s1","libraryId":"lp1","mediaType":"podcast","media":{"coverPath":"/x","metadata":{"title":"Show","author":"Host","explicit":true},
            "episodes":[{"id":"e1","title":"Old","publishedAt":10,"audioFile":{"duration":61}},
                        {"id":"e2","title":"New","publishedAt":20,"duration":30.2,"description":"<b>x</b>"}]}}"#,
        ),
        p if p.ends_with("/api/me") => json(
            r#"{"mediaProgress":[{"libraryItemId":"b1","currentTime":12.5,"duration":100,"isFinished":false,"lastUpdate":9},
            {"libraryItemId":"s1","episodeId":"e2","currentTime":30,"duration":30,"isFinished":true,"lastUpdate":8}]}"#,
        ),
        p if p.ends_with("/api/me/progress/b1") && req.method == Method::Get => json(
            r#"{"id":"p-b1","libraryItemId":"b1","currentTime":12.5,"duration":100,"isFinished":false,"lastUpdate":9}"#,
        ),
        p if p.ends_with("/api/me/progress/p-b1/remove-from-continue-listening") => json("{}"),
        p if p.ends_with("/api/items/b1/play") => json(
            r#"{"id":"sess1","currentTime":12.5,"duration":100,"chapters":[{"start":0,"end":40,"title":"One"},{"start":40,"end":100,"title":"Two"}],
            "audioTracks":[{"startOffset":50,"duration":50,"contentUrl":"/api/items/b1/file/2"},
                           {"startOffset":0,"duration":50,"contentUrl":"/api/items/b1/file/1"}]}"#,
        ),
        p if p.ends_with("/api/items/s1/play/e2") => json(
            r#"{"id":"sess2","currentTime":0,"duration":30,"audioTracks":[{"startOffset":0,"duration":30,"contentUrl":"/api/items/s1/file/9"}]}"#,
        ),
        p if p.ends_with("/api/items/b1/cover") => Response {
            status: 200,
            content_type: Some("image/jpeg".into()),
            body: vec![1, 2, 3],
            ..Default::default()
        },
        p if (p.contains("/api/session/") || p.contains("/api/me/progress/"))
            && req.method != Method::Get =>
        {
            json("{}")
        }
        _ => Response {
            status: 404,
            content_type: Some("text/plain".into()),
            body: b"Not Found".to_vec(),
            ..Default::default()
        },
    }
}

fn abs(proxy: bool) -> (Abs, Seen) {
    let (t, seen) = fake_transport(server);
    let p = proxy.then(|| Basic {
        user: "me".into(),
        password: "fake-proxy".into(),
    });
    (
        Abs::new("https://abs.example.invalid/", "fake-tok".into(), p, t).named("books"),
        seen,
    )
}

fn body(r: &Request) -> serde_json::Value {
    serde_json::from_slice(r.body.as_deref().unwrap_or(b"null")).unwrap()
}

#[spectra_rt::test]
async fn bearer_without_proxy_token_query_with_one() {
    let (a, seen) = abs(false);
    a.ping().await.unwrap();
    let r = seen.lock().unwrap()[0].clone();
    assert_eq!(r.url, "https://abs.example.invalid/api/me");
    assert_eq!(r.bearer.as_deref(), Some("fake-tok"));
    assert!(r.basic.is_none());
    assert_eq!(a.stream_headers(), ["Authorization: Bearer fake-tok"]);
    // The libraries are known after the ping: both kinds.
    assert_eq!(a.capabilities().kind_names(), ["podcast", "audiobook"]);

    let (a, seen) = abs(true);
    a.ping().await.unwrap();
    let r = seen.lock().unwrap()[0].clone();
    assert_eq!(r.url, "https://abs.example.invalid/api/me?token=fake-tok");
    assert!(r.bearer.is_none() && r.basic.is_some());
    assert!(a.stream_headers()[0].starts_with("Authorization: Basic "));
}

#[spectra_rt::test]
async fn books_walk_every_book_library_in_pages() {
    let (a, _) = abs(false);
    let ids = |v: Vec<spectra_music_core::model::Audiobook>| {
        v.into_iter().map(|b| b.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(a.books(0, 2).await.unwrap()), ["b1", "b2"]);
    assert_eq!(ids(a.books(2, 2).await.unwrap()), ["b3", "b4"]);
    assert_eq!(ids(a.books(4, 2).await.unwrap()), Vec::<String>::new());
    let b = &a.books(0, 1).await.unwrap()[0];
    assert_eq!(b.authors, ["A One", "B Two"]);
    assert_eq!(b.narrators, ["N"]);
    assert_eq!(
        (b.series.as_deref(), b.series_pos.as_deref()),
        (Some("Salt"), Some("2"))
    );
    assert_eq!(b.description.as_deref(), Some("Hi & bye"));
    assert_eq!((b.duration, b.year, b.added), (3600, Some(2024), Some(5)));
    assert_eq!(b.cover.as_deref(), Some("b1"));
}

#[spectra_rt::test]
async fn book_detail_show_and_progress() {
    let (a, _) = abs(false);
    let b = a.book("b1").await.unwrap();
    assert_eq!(b.authors, ["Ann"]);
    assert_eq!(b.chapters.len(), 2);
    assert_eq!(b.chapter_at(50.0), Some(1));
    let (s, e) = a.show("s1").await.unwrap();
    assert_eq!(
        (s.title.as_str(), s.author.as_deref(), s.episodes),
        ("Show", Some("Host"), 2)
    );
    assert_eq!(e[0].id, "s1~e2");
    assert_eq!(
        (e[0].duration, e[0].description.as_deref()),
        (30, Some("x"))
    );
    assert_eq!((e[1].duration, e[1].cover.as_deref()), (61, Some("s1")));
    let all = a.all().await.unwrap();
    assert_eq!(all[0].0, "b1");
    assert_eq!(all[0].1.position, 12.5);
    assert_eq!(all[1].0, "s1~e2");
    assert!(all[1].1.finished);
}

#[spectra_rt::test]
async fn open_session_sync_and_close() {
    let (a, seen) = abs(false);
    let o = a.open("b1").await.unwrap().unwrap();
    // Two files in start order, one EDL timeline.
    let f1 = "https://abs.example.invalid/api/items/b1/file/1";
    let f2 = "https://abs.example.invalid/api/items/b1/file/2";
    assert_eq!(
        o.url,
        format!(
            "edl://%{}%{f1},length=50.000;%{}%{f2},length=50.000",
            f1.len(),
            f2.len()
        )
    );
    assert_eq!((o.position, o.duration, o.chapters.len()), (12.5, 100.0, 2));
    // When that position was reported: the progress record's lastUpdate.
    assert_eq!(o.updated, 9);
    let play = seen
        .lock()
        .unwrap()
        .iter()
        .find(|r| r.url.ends_with("/api/items/b1/play"))
        .cloned()
        .unwrap();
    assert_eq!(play.method, Method::Post);
    assert_eq!(body(&play)["forceDirectPlay"], true);
    let p = |pos: f64, at: u64| MediaProgress {
        position: pos,
        duration: 100.0,
        finished: false,
        updated: at,
        hidden: false,
    };
    a.report("b1", &p(12.5, 1_000)).await.unwrap();
    a.report("b1", &p(22.5, 11_000)).await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert!(r.url.ends_with("/api/session/sess1/sync"), "{}", r.url);
    assert_eq!(body(&r)["timeListened"], 10.0);
    a.close("b1", &p(25.0, 14_000)).await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert!(r.url.ends_with("/api/session/sess1/close"));
    // Closed: the next report goes to /api/me/progress.
    a.report("b1", &p(30.0, 20_000)).await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert_eq!(r.method, Method::Patch);
    assert!(r.url.ends_with("/api/me/progress/b1"));
    assert_eq!(body(&r)["currentTime"], 30.0);

    // An episode: one file, its own path.
    let o = a.open("s1~e2").await.unwrap().unwrap();
    assert_eq!(o.url, "https://abs.example.invalid/api/items/s1/file/9");
    let done = MediaProgress {
        finished: true,
        ..p(30.0, 30_000)
    };
    a.close("s1~e2", &done).await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert!(r.url.ends_with("/api/me/progress/s1/e2"));
    assert_eq!(body(&r)["isFinished"], true);
}

#[spectra_rt::test]
async fn removed_from_continue_listening_and_reset() {
    // Both routes take the progress record's own id.
    let (a, seen) = abs(false);
    a.hide("b1").await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert_eq!(r.method, Method::Get);
    assert!(
        r.url
            .ends_with("/api/me/progress/p-b1/remove-from-continue-listening"),
        "{}",
        r.url
    );
    a.reset("b1", 5).await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert_eq!(r.method, Method::Delete);
    assert!(r.url.ends_with("/api/me/progress/p-b1"), "{}", r.url);
    // No progress record (never started): nothing to send.
    let n = seen.lock().unwrap().len();
    a.hide("b2").await.unwrap();
    a.reset("b2", 5).await.unwrap();
    let after = seen.lock().unwrap();
    assert!(after[n..].iter().all(|r| r.method == Method::Get));
    // The flag comes with the progress.
    let raw: raw::Progress = serde_json::from_str(
        r#"{"id":"x","libraryItemId":"b1","currentTime":3,"hideFromContinueListening":true}"#,
    )
    .unwrap();
    assert!(map::progress(&raw).1.hidden);
}

#[spectra_rt::test]
async fn proxy_streams_carry_the_token() {
    let (a, _) = abs(true);
    let o = a.open("s1~e2").await.unwrap().unwrap();
    assert_eq!(
        o.url,
        "https://abs.example.invalid/api/items/s1/file/9?token=fake-tok"
    );
}

#[spectra_rt::test]
async fn covers_and_errors() {
    let (a, seen) = abs(false);
    assert_eq!(a.cover("b1", 600).await.unwrap(), [1, 2, 3]);
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert!(
        r.url.ends_with("/api/items/b1/cover?width=600&format=jpeg"),
        "{}",
        r.url
    );
    assert_eq!(a.book("zz").await.unwrap_err(), SourceError::NotFound);
    assert_eq!(a.progress_of("zz").await.unwrap(), None);
    let deny = |status, ct: &str, proxy: bool| {
        let ct = ct.to_string();
        let (t, _) = fake_transport(move |_| Response {
            status,
            content_type: Some(ct.clone()),
            body: b"no".to_vec(),
            ..Default::default()
        });
        let p = proxy.then(|| Basic {
            user: "u".into(),
            password: "p".into(),
        });
        Arc::new(Abs::new("https://a.invalid", "t".into(), p, t))
    };
    assert_eq!(
        deny(401, "text/plain", false).ping().await.unwrap_err(),
        SourceError::Auth
    );
    assert_eq!(
        deny(401, "text/html", true).ping().await.unwrap_err(),
        SourceError::ProxyAuth
    );
    assert_eq!(
        deny(302, "text/html", false).ping().await.unwrap_err(),
        SourceError::ProxyAuth
    );
    assert_eq!(
        deny(500, "text/plain", false).ping().await.unwrap_err(),
        SourceError::Server
    );
}

#[test]
fn listened_is_wall_time_capped_by_movement() {
    let p = |pos, at| MediaProgress {
        position: pos,
        duration: 0.0,
        finished: false,
        updated: at,
        hidden: false,
    };
    assert_eq!(progress::listened((10.0, 0), &p(20.0, 5_000)), 0.0);
    assert_eq!(progress::listened((10.0, 1_000), &p(20.0, 11_000)), 10.0);
    // A seek forward is not listening; a pause is not either.
    assert_eq!(progress::listened((10.0, 1_000), &p(500.0, 3_000)), 2.0);
    assert_eq!(progress::listened((10.0, 1_000), &p(10.0, 60_000)), 0.0);
}

#[spectra_rt::test]
async fn hidden_libraries_are_left_out_and_items_carry_their_library() {
    // Names in any case or ids; unknown ones logged.
    let (t, _) = fake_transport(server);
    let a = Abs::new("https://abs.example.invalid", "fake-tok".into(), None, t)
        .named("books")
        .with_libraries(vec!["more".into(), "Nope".into()], vec!["lp1".into()]);
    assert!(a.libraries().is_empty(), "unknown before the ping");
    a.ping().await.unwrap();
    let refs: Vec<_> = a
        .libraries()
        .into_iter()
        .map(|l| (l.id, l.name, l.media, l.hidden, l.separate))
        .collect();
    assert_eq!(
        refs,
        [
            (
                "lb1".into(),
                "Books".into(),
                "audiobook".into(),
                false,
                false
            ),
            ("lp1".into(), "Pods".into(), "podcast".into(), false, true),
            ("lb2".into(), "More".into(), "audiobook".into(), true, false),
        ]
    );
    let books = a.books(0, 10).await.unwrap();
    let ids: Vec<_> = books.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["b1", "b2", "b3"]);
    assert_eq!(
        (
            books[0].library.as_deref(),
            books[0].library_name.as_deref()
        ),
        (Some("lb1"), Some("Books"))
    );
    let b = a.book("b1").await.unwrap();
    assert_eq!(b.library_name.as_deref(), Some("Books"));
    let s = &a.shows().await.unwrap()[0];
    assert_eq!(s.library.as_deref(), Some("lp1"));
    let (s, e) = a.show("s1").await.unwrap();
    assert_eq!(s.library_name.as_deref(), Some("Pods"));
    assert_eq!(e[0].library.as_deref(), Some("lp1"));
    // Explicit: the show's flag, its episodes too.
    assert!(s.explicit && e[0].explicit);
    assert!(!a.book("b1").await.unwrap().explicit);

    // A hidden library: its items are not found by id either, and a server
    // whose only book library is hidden serves no audiobooks.
    let (t, _) = fake_transport(server);
    let a = Abs::new("https://abs.example.invalid", "fake-tok".into(), None, t)
        .with_libraries(vec!["Books".into(), "lb2".into()], Vec::new());
    a.ping().await.unwrap();
    assert!(matches!(a.book("b1").await, Err(SourceError::NotFound)));
    assert!(a.books(0, 10).await.unwrap().is_empty());
    assert_eq!(a.capabilities().kind_names(), ["podcast"]);
}
