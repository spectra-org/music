//! Connecting: music off, a working account listing with covers, a refused
//! login and a missing password.

use super::*;

#[spectra_rt::test]
async fn off_says_so() {
    let mut h = start(false);
    let i = h.info(|_| true).await;
    assert_eq!(
        (i.enable, i.status.as_str(), i.player.is_none()),
        (false, "off", true)
    );
    // The default place is an app window, floated.
    assert_eq!((i.place.as_str(), i.window.as_str()), ("window", "float"));
    // Closing the window hides it.
    assert_eq!(i.close, "hide");
    // No shuffle button unless configured.
    assert!(!i.shuffle_button);
    let r = h.list("albums", None).await;
    assert_eq!(r.error.as_deref(), Some("disabled"));
    assert_eq!(h.act(action("toggle")).await, Err("disabled".into()));
}

#[spectra_rt::test]
async fn connects_and_lists_with_covers() {
    let mut h = start(true);
    let i = h.info(|i| i.status == "ok").await;
    let s = i.server.unwrap();
    assert_eq!(
        (s.name.as_str(), s.version.as_deref(), s.open_subsonic),
        ("home", Some("0.55.0"), true)
    );
    let r = h.list("albums", None).await;
    assert!(r.ok);
    let MusicEntry::Item(MusicItem::Album(a)) = &r.items[0] else {
        panic!("{r:?}")
    };
    assert_eq!(a.cover, None, "fetched in the background");
    let c = timeout(WAIT, async {
        loop {
            if let Ok(Event::MusicCover(c)) = h.rx.recv().await {
                return c;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(
        (c.id.as_str(), c.cover_id.as_str()),
        ("home:a1", "home:al-a1")
    );
    assert!(
        c.path.ends_with("music/covers/home@al-a1-600.jpg"),
        "{}",
        c.path
    );
    assert_eq!(std::fs::read(&c.path).unwrap(), JPEG);
    // Cached now: the next reply has the path.
    let r = h.list("album", Some("a1")).await;
    let Some(MusicItem::Album(head)) = &r.head else {
        panic!()
    };
    assert_eq!(head.cover.as_deref(), Some(c.path.as_str()));
    assert_eq!(r.title.as_deref(), Some("Album"));
    assert_eq!(r.items.len(), 3);
    assert_eq!(
        h.list("album", Some("nope")).await.error.as_deref(),
        Some("not_found")
    );
    assert_eq!(
        h.list("albums_x", None).await.error.as_deref(),
        Some("bad_request")
    );
    let home = h.list("home", None).await;
    let shelves: Vec<&str> = home
        .items
        .iter()
        .map(|e| match e {
            MusicEntry::Shelf { shelf, .. } => shelf.as_str(),
            _ => panic!(),
        })
        .collect();
    assert_eq!(shelves, ["recent", "newest", "starred", "random"]);
}

#[spectra_rt::test]
async fn refused_login_is_an_error_kind() {
    let bus = Bus::new();
    let mut rx = bus.subscribe();
    let src = Arc::new(FakeSource::lib());
    *src.fail.lock().unwrap() = Some(SourceError::ProxyAuth);
    let d = tempfile::tempdir().unwrap();
    let _t = spectra_rt::spawn(run(
        bus.clone(),
        config(true),
        bare_deps(src, d.path()),
        d.path().join("music"),
    ));
    let i = timeout(WAIT, async {
        loop {
            if let Ok(Event::MusicInfoChanged(i)) = rx.recv().await
                && i.status == "error"
            {
                return i;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(i.error.as_deref(), Some("proxy_auth"));
}

#[spectra_rt::test]
async fn missing_password_is_no_password() {
    let bus = Bus::new();
    let mut rx = bus.subscribe();
    let d = tempfile::tempdir().unwrap();
    let mut deps = bare_deps(Arc::new(FakeSource::lib()), d.path());
    deps.source = None;
    let _t = spectra_rt::spawn(run(bus.clone(), config(true), deps, d.path().join("music")));
    let i = timeout(WAIT, async {
        loop {
            if let Ok(Event::MusicInfoChanged(i)) = rx.recv().await
                && i.status == "error"
            {
                return i;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(i.error.as_deref(), Some("no_password"));
}

/// At an autologin the keyring is locked until the lock screen's PAM
/// run unlocks it. No prompt and no error meanwhile ("keyring" on the
/// account); connected by itself within a second of the unlock.
#[spectra_rt::test]
async fn a_locked_keyring_waits_then_connects_by_itself() {
    const PING: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","type":"navidrome","serverVersion":"0.55.2"}}"#;
    let bus = Bus::new();
    let mut rx = bus.subscribe();
    let d = tempfile::tempdir().unwrap();
    let mut deps = bare_deps(Arc::new(FakeSource::lib()), d.path());
    deps.source = None;
    deps.transport = fake_transport(|_| json(PING)).0;
    let store = Arc::new(FakeStore::locked());
    store
        .items
        .lock()
        .unwrap()
        .insert("music/home".into(), "pw".into());
    deps.secrets = store.clone();
    let _t = spectra_rt::spawn(run(bus.clone(), config(true), deps, d.path().join("music")));
    let mut next = async |ok: &dyn Fn(&MusicInfo) -> bool| loop {
        if let Ok(Event::MusicInfoChanged(i)) = rx.recv().await
            && ok(&i)
        {
            return i;
        }
    };
    let i = timeout(
        WAIT,
        next(&|i| i.accounts.first().is_some_and(|a| a.status == "keyring")),
    )
    .await
    .unwrap();
    assert_eq!(
        (i.status.as_str(), i.error.as_deref()),
        ("connecting", None)
    );
    assert_eq!(i.accounts[0].error, None);
    assert_eq!(store.prompts(), 0);
    store.unlock_now();
    timeout(Duration::from_secs(1), next(&|i| i.status == "ok"))
        .await
        .expect("connected within 1 s of the unlock");
    assert_eq!(store.prompts(), 0);
}
