//! Several accounts at once, merged (two Subsonic fakes, the same
//! server ids on both), one account's view, calls routed to the owner;
//! and the kind rules end to end (an audiobook from a third provider: no
//! gapless, no scrobble, the music queue back when it ends).

use spectra_music_core::model::MediaKind;

use super::*;

struct Three {
    h: H,
    work: Arc<FakeSource>,
    abs: Arc<FakeSource>,
}

fn named(tracks: &[(&str, MediaKind)]) -> FakeSource {
    FakeSource {
        tracks: tracks
            .iter()
            .map(|(id, m)| {
                let mut t = track(id, "a1", 100);
                t.item.media = *m;
                t
            })
            .collect(),
        album_cover: Mutex::new("al-a1".into()),
        ..Default::default()
    }
}

fn start_three() -> Three {
    let home = Arc::new(FakeSource::lib());
    let work = Arc::new(named(&[("w1", MediaKind::Music), ("w2", MediaKind::Music)]));
    let abs = Arc::new(named(&[("b1", MediaKind::Audiobook)]));
    let fixed = Fixed(vec![
        ("home".into(), home.clone() as Arc<dyn Provider>),
        ("work".into(), work.clone() as Arc<dyn Provider>),
        ("abs".into(), abs.clone() as Arc<dyn Provider>),
    ]);
    let mut cfg = config(true);
    for n in ["work", "abs"] {
        let mut a = cfg.accounts[0].clone();
        a.name = n.into();
        cfg.accounts.push(a);
    }
    cfg.validate().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let mut ed = engine_deps(home.clone(), player.clone(), &clock, MprisMode::Off);
    ed.source = Some(fixed.clone());
    let host = TestHost::new(ed, dir.path().join("music"));
    let bus = Bus::new();
    let rx = bus.subscribe();
    let mut d = deps(home.clone(), &clock, host.clone());
    d.source = Some(fixed);
    let task = spectra_rt::spawn(run(bus.clone(), cfg, d, dir.path().join("music")));
    Three {
        h: H {
            bus,
            rx,
            src: home,
            player,
            clock,
            dir,
            host,
            task,
        },
        work,
        abs,
    }
}

fn item_ids(r: &MusicResult) -> Vec<String> {
    r.items
        .iter()
        .map(|e| match e {
            MusicEntry::Item(i) => i.id().to_string(),
            other => panic!("{other:?}"),
        })
        .collect()
}

async fn list_of(h: &mut H, req: MusicListReq) -> MusicResult {
    match h.ask(MusicRequest::List(req)).await {
        MusicReply::Result(r) => r,
        other => panic!("{other:?}"),
    }
}

#[spectra_rt::test]
async fn accounts_merge_and_route() {
    let Three { mut h, work, .. } = start_three();
    let i = h
        .info(|i| i.status == "ok" && i.accounts.iter().all(|a| a.status == "ok"))
        .await;
    let names: Vec<&str> = i.accounts.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["home", "work", "abs"]);
    let a = &i.accounts[1];
    assert_eq!(
        (a.kind.as_str(), a.media.as_slice()),
        ("subsonic", &["music".to_string()][..])
    );
    assert!(a.features.contains(&"star".to_string()) && a.features.contains(&"similar".into()));
    h.synced().await;
    // Merged: the same server id on two accounts is two albums.
    let r = h.list("albums", None).await;
    let ids = item_ids(&r);
    assert!(
        ids.contains(&"home:a1".into()) && ids.contains(&"work:a1".into()),
        "{ids:?}"
    );
    let r = h.list("album", Some("work:a1")).await;
    assert_eq!(item_ids(&r), ["work:w1", "work:w2"]);
    // An old id: the default (first) account's.
    let r = h.list("album", Some("a1")).await;
    assert_eq!(item_ids(&r)[0], "home:t1");
    // One account's view.
    let only = |kind: &str| MusicListReq {
        req: "r".into(),
        kind: kind.into(),
        account: Some("work".into()),
        ..Default::default()
    };
    assert_eq!(
        item_ids(&list_of(&mut h, only("albums")).await),
        ["work:a1"]
    );
    let songs = item_ids(&list_of(&mut h, only("songs")).await);
    assert_eq!(songs, ["work:w1", "work:w2"]);
    let bad = list_of(
        &mut h,
        MusicListReq {
            account: Some("nope".into()),
            ..only("albums")
        },
    )
    .await;
    assert_eq!(bad.error.as_deref(), Some("bad_request"));
    // Stars go to the owning account, with its own id.
    h.act(MusicActionReq {
        id: Some("work:w2".into()),
        on: Some(true),
        ..action("star")
    })
    .await
    .unwrap();
    assert_eq!(work.stars.lock().unwrap()[0].0, "w2");
    assert!(h.src.stars.lock().unwrap().is_empty());
    // Playing a work album streams from work.
    h.act(MusicActionReq {
        album: Some("work:a1".into()),
        ..action("play")
    })
    .await
    .unwrap();
    let c = h.cmds(1).await;
    let PlayerCmd::Load { media, next, .. } = &c[0] else {
        panic!("{c:?}")
    };
    assert!(media.url.ends_with("id=w1"), "{media:?}");
    assert!(
        next.as_ref().unwrap().url.ends_with("id=w2"),
        "gapless within music"
    );
}

#[spectra_rt::test(paused)]
async fn an_audiobook_plays_by_its_rules_and_music_comes_back() {
    let Three { mut h, abs, .. } = start_three();
    h.info(|i| i.accounts.iter().all(|a| a.status == "ok"))
        .await;
    h.act(MusicActionReq {
        album: Some("home:a1".into()),
        start: Some(1),
        ..action("play")
    })
    .await
    .unwrap();
    let c = h.cmds(1).await;
    let PlayerCmd::Load { media, .. } = &c[0] else {
        panic!()
    };
    h.player.send(PlayerEvent::Started(media.token));
    h.info(|i| i.player.as_ref().is_some_and(|p| p.playing))
        .await;
    // A book: the music queue is kept aside.
    h.act(MusicActionReq {
        album: Some("abs:a1".into()),
        ..action("play")
    })
    .await
    .unwrap();
    let c = h.cmds(1).await;
    let Some(PlayerCmd::Load { media, next, .. }) = c.last() else {
        panic!("{c:?}")
    };
    assert!(media.url.ends_with("id=b1"));
    assert!(next.is_none(), "no gapless for a book");
    h.player.send(PlayerEvent::Started(media.token));
    let i = h
        .info(|i| {
            i.player
                .as_ref()
                .is_some_and(|p| p.track.id == "abs:b1" && p.count == 1)
        })
        .await;
    assert_eq!(i.player.unwrap().track.media, MediaKind::Audiobook);
    spectra_rt::time::sleep(Duration::from_secs(80)).await;
    assert!(
        abs.scrobbles.lock().unwrap().is_empty(),
        "books never scrobble"
    );
    // The book ends: the music queue is back where it was, paused.
    h.player.send(PlayerEvent::Idle);
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.count == 3))
        .await;
    let p = i.player.unwrap();
    assert_eq!(
        (p.index, p.track.id.as_str(), p.playing),
        (1, "home:t2", false)
    );
    let saved = std::fs::read_to_string(h.dir.path().join("music/player.json")).unwrap();
    assert!(saved.contains("\"stash\":{}"), "{saved}");
}
