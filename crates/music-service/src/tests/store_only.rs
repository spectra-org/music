//! Once synced, every library view answers from the store, never
//! waiting on the server; what isn't stored yet is asked once, then kept.

use super::*;

fn asked(h: &H) -> Vec<&'static str> {
    std::mem::take(&mut *h.src.asked.lock().unwrap())
}

fn start_with_playlist(on: bool) -> H {
    let src = Arc::new(FakeSource::lib());
    *src.with_playlist.lock().unwrap() = on;
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let host = TestHost::new(
        engine_deps(src.clone(), player.clone(), &clock, MprisMode::Off),
        dir.path().join("music"),
    );
    start_at(config(true), src, dir, clock, player, host)
}

fn req(kind: &str, f: impl FnOnce(&mut MusicListReq)) -> MusicListReq {
    let mut r = MusicListReq {
        req: "s".into(),
        kind: kind.into(),
        ..Default::default()
    };
    f(&mut r);
    r
}

#[spectra_rt::test]
async fn after_a_sync_no_view_asks_the_server() {
    let mut h = start_with_playlist(true);
    h.synced().await;
    let _ = asked(&h);
    let reqs = vec![
        req("album", |r| r.id = Some("a1".into())),
        req("artist", |r| r.id = Some("ar1".into())),
        req("playlist", |r| r.id = Some("p1".into())),
        req("playlists", |_| {}),
        req("artists", |_| {}),
        req("artists", |r| r.sort = Some("frequent".into())),
        req("albums", |r| r.sort = Some("alpha".into())),
        req("albums", |r| r.genre = Some("Rock".into())),
        req("songs", |r| r.sort = Some("newest".into())),
        req("genres", |_| {}),
        req("home", |_| {}),
        req("search", |r| r.query = Some("title".into())),
    ];
    for _ in 0..3 {
        for r in &reqs {
            let MusicReply::Result(res) = h.ask(MusicRequest::List(r.clone())).await else {
                panic!()
            };
            assert!(res.ok, "{} {res:?}", r.kind);
            assert!(!res.items.is_empty(), "{} empty", r.kind);
        }
    }
    assert_eq!(asked(&h), Vec::<&str>::new(), "the server was asked");
}

#[spectra_rt::test]
async fn not_stored_yet_asks_once_then_keeps_it() {
    let mut h = start_with_playlist(false);
    h.synced().await;
    // Added on the server after the sync.
    *h.src.with_playlist.lock().unwrap() = true;
    let _ = asked(&h);
    let p = || req("playlist", |r| r.id = Some("p1".into()));
    let MusicReply::Result(r) = h.ask(MusicRequest::List(p())).await else {
        panic!()
    };
    assert_eq!(r.items.len(), 3, "{r:?}");
    assert_eq!(asked(&h), ["playlist"]);
    let MusicReply::Result(r) = h.ask(MusicRequest::List(p())).await else {
        panic!()
    };
    assert_eq!(r.items.len(), 3);
    assert!(asked(&h).is_empty(), "kept in the store");
}
