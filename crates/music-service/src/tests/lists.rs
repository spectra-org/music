//! The music app's lists: songs, genres, a genre's albums, top
//! artists, from the store and (before the first sync) the server; the
//! Subsonic calls behind them; `state.music.layout`.

use super::*;

fn ids(r: &MusicResult) -> Vec<String> {
    r.items
        .iter()
        .map(|e| match e {
            // Every id is the account's; compared without it.
            MusicEntry::Item(i) => match i.id().strip_prefix("home:") {
                Some(id) => id.to_string(),
                None if matches!(i, MusicItem::Genre(_)) => i.id().to_string(),
                None => panic!("not scoped: {i:?}"),
            },
            other => panic!("{other:?}"),
        })
        .collect()
}

impl H {
    async fn page(&mut self, req: MusicListReq) -> MusicResult {
        match self
            .ask(MusicRequest::List(MusicListReq {
                req: "l".into(),
                ..req
            }))
            .await
        {
            MusicReply::Result(r) => r,
            other => panic!("{other:?}"),
        }
    }

    async fn songs(&mut self, sort: &str, offset: u32, size: u32) -> MusicResult {
        self.page(MusicListReq {
            kind: "songs".into(),
            sort: Some(sort.into()),
            offset: Some(offset),
            size: Some(size),
            ..Default::default()
        })
        .await
    }
}

#[spectra_rt::test]
async fn songs_sorts_and_pages_from_the_store() {
    let mut h = start(true);
    h.synced().await;
    let r = h.songs("frequent", 0, 10).await;
    assert!(r.ok, "{r:?}");
    assert_eq!(ids(&r), ["t3", "t2", "t1"]);
    assert!(!r.more);
    assert_eq!(ids(&h.songs("newest", 0, 2).await), ["t3", "t2"]);
    let r = h.songs("newest", 0, 2).await;
    assert!(r.more, "a full page: maybe more");
    let r = h.songs("newest", 2, 2).await;
    assert_eq!((ids(&r), r.more), (vec!["t1".to_string()], false));
    assert_eq!(ids(&h.songs("recent", 0, 10).await), ["t3", "t2", "t1"]);
    assert_eq!(ids(&h.songs("alpha", 0, 10).await), ["t1", "t2", "t3"]);
    assert!(h.songs("starred", 0, 10).await.items.is_empty());
    assert_eq!(h.songs("random", 0, 10).await.items.len(), 3);
    let r = h.songs("loudest", 0, 10).await;
    assert_eq!(r.error.as_deref(), Some("bad_request"));
    // Tracks carry the album's cover and can be played by id.
    let r = h.songs("alpha", 0, 1).await;
    let MusicEntry::Item(MusicItem::Track(t)) = &r.items[0] else {
        panic!("{r:?}")
    };
    assert_eq!(t.album_id.as_deref(), Some("home:a1"));
    let mut play = action("play");
    play.items = vec!["t2".into()];
    h.act(play).await.unwrap();
}

#[spectra_rt::test]
async fn genres_genre_albums_and_top_artists_from_the_store() {
    let mut h = start(true);
    h.synced().await;
    let r = h.list("genres", None).await;
    assert!(r.ok, "{r:?}");
    let v = serde_json::to_value(&r.items).unwrap();
    assert_eq!(
        v,
        serde_json::json!([{"kind":"genre","id":"Rock","name":"Rock","albums":1,"songs":3}])
    );
    let by = |genre: &str, sort: &str| MusicListReq {
        kind: "albums".into(),
        genre: Some(genre.into()),
        sort: Some(sort.into()),
        offset: Some(0),
        size: Some(500),
        ..Default::default()
    };
    for sort in ["alpha", "newest", "random", "frequent"] {
        assert_eq!(ids(&h.page(by("Rock", sort)).await), ["a1"], "{sort}");
    }
    assert!(h.page(by("Jazz", "alpha")).await.items.is_empty());
    assert_eq!(
        h.page(by("", "alpha")).await.error.as_deref(),
        Some("bad_request")
    );
    let top = |sort: Option<&str>, size| MusicListReq {
        kind: "artists".into(),
        sort: sort.map(Into::into),
        size,
        ..Default::default()
    };
    let r = h.page(top(Some("frequent"), Some(5))).await;
    assert_eq!(ids(&r), ["ar1"], "6 plays");
    assert!(matches!(
        &r.items[0],
        MusicEntry::Item(MusicItem::Artist(_))
    ));
    assert_eq!(ids(&h.page(top(None, None)).await), ["ar1"], "A-Z");
    assert_eq!(ids(&h.page(top(Some("alpha"), None)).await), ["ar1"]);
    assert_eq!(
        h.page(top(Some("newest"), None)).await.error.as_deref(),
        Some("bad_request")
    );
}

/// Before the first sync (here: the listing fails, so the store stays
/// empty) the server answers.
#[spectra_rt::test]
async fn before_the_first_sync_the_server_answers() {
    let src = Arc::new(FakeSource::lib());
    *src.listing_fail.lock().unwrap() = true;
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let host = TestHost::new(
        engine_deps(src.clone(), player.clone(), &clock, MprisMode::Off),
        dir.path().join("music"),
    );
    let mut h = start_at(config(true), src, dir, clock, player, host);
    h.info(|i| i.library.status == "error").await;
    let r = h.songs("newest", 1, 5).await;
    assert_eq!(ids(&r), ["t2", "t3"]);
    let r = h.list("genres", None).await;
    assert_eq!(ids(&r), ["Rock"]);
    let r = h
        .page(MusicListReq {
            kind: "albums".into(),
            genre: Some("Rock".into()),
            ..Default::default()
        })
        .await;
    assert_eq!(ids(&r), ["a1"]);
    let r = h
        .page(MusicListReq {
            kind: "artists".into(),
            sort: Some("frequent".into()),
            size: Some(3),
            ..Default::default()
        })
        .await;
    assert_eq!(ids(&r), ["ar1"], "from the albums' play counts");
}

#[spectra_rt::test]
async fn layout_is_published() {
    let mut c = config(true);
    c.layout = toml::from_str(
        "nav = \"bottom\"\npages = [\"home\", \"genres\"]\n[[home]]\nkind = \"genre\"\nsource = \"Rock\"\ncount = 8\n",
    )
    .unwrap();
    let mut h = start_with(c, MprisMode::Off);
    let i = h.info(|i| i.layout.nav == "bottom").await;
    assert_eq!(i.layout.pages, ["home", "genres"]);
    assert_eq!(i.layout.now_playing, "panel");
    let s = &i.layout.home[0];
    assert_eq!(
        (
            s.kind.as_str(),
            s.source.as_deref(),
            s.count,
            s.look.as_deref()
        ),
        ("genre", Some("Rock"), Some(8), None)
    );
    assert_eq!(i.home, ["recent", "newest", "starred", "random"], "kept");
    assert!(i.search.history, "default on");
}

// ---- the Subsonic calls ----

#[spectra_rt::test]
async fn subsonic_genres_songs_and_track_details() {
    let (t, seen) = fake_transport(|req| {
        let u = &req.url;
        if u.contains("/rest/getGenres?") {
            json(
                r#"{"subsonic-response":{"status":"ok","genres":{"genre":[{"value":"Rock","songCount":9,"albumCount":2},{"value":"","songCount":1,"albumCount":1}]}}}"#,
            )
        } else if u.contains("/rest/getAlbumList2?") {
            json(
                r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[{"id":"a1","name":"N","genre":"Rock","genres":[{"name":"Rock"},{"name":"Indie"}]}]}}}"#,
            )
        } else if u.contains("/rest/getAlbum?") {
            json(
                r#"{"subsonic-response":{"status":"ok","album":{"id":"a1","name":"N","coverArt":"al-a1","song":[{"id":"s1","title":"x","created":"1970-01-01T00:00:01Z","played":"1970-01-01T00:00:02Z","playCount":7,"starred":"1970-01-01T00:00:03Z"}]}}}"#,
            )
        } else if u.contains("/rest/getRandomSongs?") || u.contains("/rest/search3?") {
            let key = if u.contains("search3") {
                "searchResult3"
            } else {
                "randomSongs"
            };
            json(&format!(
                r#"{{"subsonic-response":{{"status":"ok","{key}":{{"song":[{{"id":"s1","albumId":"a1"}}]}}}}}}"#
            ))
        } else {
            json(r#"{"subsonic-response":{"status":"failed","error":{"code":0}}}"#)
        }
    });
    let c = client("", store(&[("music/home", "pw")]), t).await.unwrap();
    let g = c.genres().await.unwrap();
    assert_eq!(g.len(), 1, "a nameless genre is left out");
    assert_eq!((g[0].id.as_str(), g[0].albums, g[0].songs), ("Rock", 2, 9));
    let a = c.library_albums(0, 500).await.unwrap();
    assert_eq!(a[0].genres, ["Rock", "Indie"]);
    let last = |seen: &Seen| seen.lock().unwrap().last().unwrap().url.clone();
    c.genre_albums("Hip Hop", 40, 20).await.unwrap();
    assert!(
        last(&seen).ends_with("&type=byGenre&genre=Hip%20Hop&size=20&offset=40"),
        "{}",
        last(&seen)
    );
    let (_, tracks) = c.library_album("a1").await.unwrap();
    let s = &tracks[0];
    assert_eq!(
        (s.created, s.played, s.play_count, s.starred_at),
        (Some(1000), Some(2000), Some(7), Some(3000))
    );
    assert_eq!(s.track.cover.as_deref(), Some("al-a1"));
    let r = c.songs(AlbumSort::Random, 0, 30).await.unwrap();
    assert_eq!(r.len(), 1);
    assert!(last(&seen).contains("/rest/getRandomSongs?") && last(&seen).ends_with("&size=30"));
    c.songs(AlbumSort::Newest, 60, 30).await.unwrap();
    assert!(
        last(&seen).ends_with("&query=&artistCount=0&albumCount=0&songCount=30&songOffset=60"),
        "{}",
        last(&seen)
    );
}
