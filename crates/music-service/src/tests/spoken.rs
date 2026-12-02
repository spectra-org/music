//! End to end: an Audiobookshelf account (the real adapter on a
//! fake transport) synced into the store, its books, shows, episodes and
//! what to continue listed, a book played from its session at the
//! provider's position, chapters and skips, progress through the session,
//! closed on stop, an episode marked played.

use spectra_music_core::model::{MediaKind, MusicListReq};

use super::*;
use crate::audiobookshelf::Abs;

fn start_abs() -> (H, Seen) {
    start_abs_with(Vec::new(), Vec::new())
}

/// `hide`, `separate`: the account's `hide_libraries`, `separate_libraries`.
fn start_abs_with(hide: Vec<String>, separate: Vec<String>) -> (H, Seen) {
    start_abs_on(crate::audiobookshelf::tests::server, hide, separate)
}

/// As `start_abs_with`, on the fake server `server`.
pub(super) fn start_abs_on(
    server: fn(&crate::http::Request) -> crate::http::Response,
    hide: Vec<String>,
    separate: Vec<String>,
) -> (H, Seen) {
    let (t, seen) = fake_transport(server);
    let abs = Abs::new("https://abs.example.invalid", "fake-tok".into(), None, t)
        .named("abs")
        .with_libraries(hide, separate.clone());
    let abs = Arc::new(abs);
    let fixed = Fixed(vec![("abs".into(), abs as Arc<dyn Provider>)]);
    let mut cfg = config(true);
    cfg.accounts[0].name = "abs".into();
    cfg.accounts[0].separate_libraries = separate;
    let src = Arc::new(FakeSource::lib());
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let mut ed = engine_deps(src.clone(), player.clone(), &clock, MprisMode::Off);
    ed.source = Some(fixed.clone());
    let host = TestHost::new(ed, dir.path().join("music"));
    let bus = Bus::new();
    let rx = bus.subscribe();
    let mut d = deps(src.clone(), &clock, host.clone());
    d.source = Some(fixed);
    let task = spectra_rt::spawn(run(bus.clone(), cfg, d, dir.path().join("music")));
    let h = H {
        bus,
        rx,
        src,
        player,
        clock,
        dir,
        host,
        task,
    };
    (h, seen)
}

pub(super) fn ids(r: &MusicResult) -> Vec<String> {
    r.items
        .iter()
        .map(|e| match e {
            MusicEntry::Item(i) => i.id().to_string(),
            other => panic!("{other:?}"),
        })
        .collect()
}

impl H {
    async fn continue_of(&mut self, media: &str) -> MusicResult {
        match self
            .ask(MusicRequest::List(MusicListReq {
                req: "c".into(),
                kind: "continue".into(),
                media: Some(media.into()),
                ..Default::default()
            }))
            .await
        {
            MusicReply::Result(r) => r,
            other => panic!("{other:?}"),
        }
    }
}

fn sent(seen: &Seen, path: &str) -> bool {
    seen.lock().unwrap().iter().any(|r| r.url.contains(path))
}

#[spectra_rt::test(paused)]
async fn an_audiobookshelf_account_end_to_end() {
    let (mut h, seen) = start_abs();
    let i = h.info(|i| i.status == "ok").await;
    assert_eq!(i.accounts[0].media, ["podcast", "audiobook"]);
    h.synced().await;
    // The one show is explicit: hidden, so no podcasts to show, until
    // the filter is switched off while running.
    let i = h.info(|i| i.spoken.books == 4).await;
    assert_eq!((i.spoken.shows, i.spoken.explicit.as_str()), (0, "hide"));
    assert!(h.list("shows", None).await.items.is_empty());
    h.act(MusicActionReq {
        mode: Some("show".into()),
        ..action("explicit")
    })
    .await
    .unwrap();
    let i = h.info(|i| i.spoken.shows == 1).await;
    assert_eq!((i.spoken.explicit.as_str(), i.spoken.rev), ("show", 1));
    assert!(h.dir.path().join("music/filters.json").is_file());
    let r = h.list("books", None).await;
    assert_eq!(ids(&r), ["abs:b1", "abs:b2", "abs:b3", "abs:b4"]);
    // The book's chapters come from the server once, then the store.
    let r = h.list("book", Some("abs:b1")).await;
    let Some(MusicItem::Book(b)) = &r.head else {
        panic!("{r:?}")
    };
    assert_eq!(
        (b.chapters.len(), b.progress.as_ref().map(|p| p.position)),
        (2, Some(12.5))
    );
    assert_eq!(ids(&h.continue_of("audiobook").await), ["abs:b1"]);
    let r = h.list("show", Some("abs:s1")).await;
    // Oldest first; e2, the newer, is finished: the show is
    // through, nothing to continue (e1 is before it).
    assert_eq!(ids(&r), ["abs:s1~e1", "abs:s1~e2"]);
    let Some(MusicEntry::Item(MusicItem::Episode(e))) = r.items.get(1) else {
        panic!()
    };
    assert_eq!(e.state(), "played");
    assert!(h.continue_of("podcast").await.items.is_empty());
    let r = h.list("shows", None).await;
    let Some(MusicEntry::Item(MusicItem::Show(s))) = r.items.first() else {
        panic!()
    };
    assert_eq!(s.new_episodes, 1);

    // Played: the session's files at the provider's position.
    h.act(MusicActionReq {
        items: vec!["abs:b1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    let c = h.cmds(1).await;
    let Some(PlayerCmd::Load { media, next, .. }) =
        c.iter().find(|c| matches!(c, PlayerCmd::Load { .. }))
    else {
        panic!("{c:?}")
    };
    assert!(media.url.starts_with("edl://"), "{}", media.url);
    // The provider's 12.5 s, last reported ~17 min ago (the fake's
    // lastUpdate against the clock): smart rewind ~13 s, held at the
    // chapter's start.
    assert_eq!((media.start, next.is_none()), (0.0, true));
    h.player.send(PlayerEvent::Started(media.token));
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.playing))
        .await;
    assert_eq!(i.player.unwrap().track.media, MediaKind::Audiobook);
    h.act(MusicActionReq {
        value: Some(1.0),
        ..action("chapter")
    })
    .await
    .unwrap();
    assert!(h.cmds(1).await.contains(&PlayerCmd::Seek(40.0)));
    h.act(action("skip_back")).await.unwrap();
    assert!(h.cmds(1).await.contains(&PlayerCmd::Seek(10.0)));
    // Seeks report at once, through the session.
    h.wait_for("session sync", |_| sent(&seen, "/api/session/sess1/sync"))
        .await;
    h.act(action("stop")).await.unwrap();
    h.wait_for("session close", |_| sent(&seen, "/api/session/sess1/close"))
        .await;
    // The store follows what the player reported.
    let r = h.continue_of("audiobook").await;
    let Some(MusicEntry::Item(MusicItem::Book(b))) = r.items.first() else {
        panic!("{r:?}")
    };
    assert_eq!(b.progress.as_ref().map(|p| p.position), Some(10.0));

    // Books never ask for lyrics (nothing goes to LRCLIB).
    let r = h.list("lyrics", Some("abs:b1")).await;
    assert!(r.ok && r.lyrics.is_none(), "{r:?}");

    // An episode marked played: the provider and the store.
    h.act(MusicActionReq {
        id: Some("abs:s1~e1".into()),
        on: Some(true),
        ..action("mark_played")
    })
    .await
    .unwrap();
    assert!(sent(&seen, "/api/me/progress/s1/e1"));
    assert!(h.continue_of("podcast").await.items.is_empty());
}

#[spectra_rt::test(paused)]
async fn libraries_hidden_and_kept_apart() {
    // "More" hidden, "Pods" (by name) kept apart.
    let (mut h, _) = start_abs_with(vec!["More".into()], vec!["pods".into()]);
    let i = h.info(|i| i.status == "ok").await;
    let libs: Vec<_> = i.accounts[0]
        .libraries
        .iter()
        .map(|l| (l.id.as_str(), l.hidden, l.separate))
        .collect();
    assert_eq!(
        libs,
        [
            ("lb1", false, false),
            ("lp1", false, true),
            ("lb2", true, false)
        ]
    );
    h.synced().await;
    assert_eq!(
        ids(&h.list("books", None).await),
        ["abs:b1", "abs:b2", "abs:b3"]
    );
    h.act(MusicActionReq {
        mode: Some("show".into()),
        ..action("explicit")
    })
    .await
    .unwrap();
    let i = h.info(|i| i.spoken.explicit == "show").await;
    assert_eq!(i.spoken.spaces.len(), 1);
    assert_eq!(
        (i.spoken.spaces[0].id.as_str(), i.spoken.spaces[0].count),
        ("lp1", 1)
    );
    assert!(h.list("shows", None).await.items.is_empty());
    assert!(h.continue_of("podcast").await.items.is_empty());
    let r = match h
        .ask(MusicRequest::List(MusicListReq {
            req: "l".into(),
            kind: "shows".into(),
            library: Some("lp1".into()),
            ..Default::default()
        }))
        .await
    {
        MusicReply::Result(r) => r,
        other => panic!("{other:?}"),
    };
    assert_eq!(ids(&r), ["abs:s1"]);
    // Its show page still opens.
    assert_eq!(h.list("show", Some("abs:s1")).await.items.len(), 2);
}

/// A show whose change marker stayed is not fetched again (its episodes
/// and their progress stay); `sync --full` fetches it.
#[spectra_rt::test(paused)]
async fn unchanged_shows_are_not_fetched_again() {
    let (mut h, seen) = start_abs();
    h.synced().await;
    let show_calls = || {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|r| {
                r.url
                    .split('?')
                    .next()
                    .unwrap_or("")
                    .ends_with("/api/items/s1")
            })
            .count()
    };
    assert_eq!(show_calls(), 1);
    let sync = async |h: &mut H, mode: Option<&str>| {
        h.act(MusicActionReq {
            mode: mode.map(str::to_string),
            ..action("sync")
        })
        .await
        .unwrap();
        h.info(|i| i.library.status == "syncing").await;
        h.synced().await;
    };
    sync(&mut h, None).await;
    assert_eq!(show_calls(), 1);
    h.act(MusicActionReq {
        mode: Some("show".into()),
        ..action("explicit")
    })
    .await
    .unwrap();
    h.info(|i| i.spoken.shows == 1).await;
    let r = h.list("show", Some("abs:s1")).await;
    assert_eq!(ids(&r), ["abs:s1~e1", "abs:s1~e2"]);
    let Some(MusicEntry::Item(MusicItem::Episode(e))) = r.items.get(1) else {
        panic!()
    };
    assert!(e.progress.as_ref().is_some_and(|p| p.finished));
    sync(&mut h, Some("full")).await;
    assert_eq!(show_calls(), 2);
}
