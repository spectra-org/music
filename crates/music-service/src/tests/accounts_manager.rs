//! The accounts manager. Every account with its server, store and
//! sync; one account synced; turned off, paused, reset (the overlay file,
//! never the config); an account added with its password checked against a
//! fake server and stored in a fake keyring; a refused one stores nothing.

use spectra_music_core::config::overlay::{self, Overlay};
use spectra_music_core::model::MusicAccountForm;

use super::*;

fn overlay_of(h: &H) -> Overlay {
    overlay::load(&h.dir.path().join("music").join(overlay::FILE))
}

fn on(name: &str, account: &str, on: bool) -> MusicActionReq {
    MusicActionReq {
        account: Some(account.into()),
        on: Some(on),
        ..action(name)
    }
}

#[spectra_rt::test]
async fn every_account_with_server_store_and_sync() {
    let mut h = start(true);
    let i = h
        .info(|i| {
            i.library.status == "ok" && i.accounts.first().is_some_and(|a| a.counts.albums > 0)
        })
        .await;
    let a = &i.accounts[0];
    assert_eq!(a.name, "home");
    assert_eq!(
        (a.host.as_str(), a.source.as_str()),
        ("m.invalid", "config")
    );
    assert!(a.enabled && a.auto_sync && a.changed.is_empty());
    assert_eq!(a.auth, "password");
    assert_eq!(a.sync.status, "idle");
    assert!(a.sync.synced_at.is_some() && a.sync.took_ms.is_some());
    assert!(
        a.config.starts_with("[[accounts]]\nname = \"home\""),
        "{}",
        a.config
    );
    // The host gets none of it (privacy).
    let host = i.clone().for_host();
    assert!(host.accounts[0].host.is_empty() && host.accounts[0].config.is_empty());
}

#[spectra_rt::test]
async fn one_account_synced_on_its_own() {
    let mut h = start(true);
    h.synced().await;
    assert_eq!(
        h.act(MusicActionReq {
            account: Some("nope".into()),
            ..action("sync")
        })
        .await,
        Err("not_found".into())
    );
    h.act(MusicActionReq {
        account: Some("home".into()),
        ..action("sync")
    })
    .await
    .unwrap();
    h.info(|i| i.accounts[0].sync.status == "syncing" || i.accounts[0].sync.status == "waiting")
        .await;
    h.info(|i| i.accounts[0].sync.status == "idle" && i.library.status == "ok")
        .await;
    // Stopping when nothing runs is fine.
    h.act(action("sync_stop")).await.unwrap();
}

#[spectra_rt::test]
async fn turned_off_and_paused_go_to_the_overlay_only() {
    let mut h = start(true);
    h.ready().await;
    h.act(on("account_auto_sync", "home", false)).await.unwrap();
    h.info(|i| !i.accounts[0].auto_sync).await;
    h.act(on("account_enable", "home", false)).await.unwrap();
    let i = h.info(|i| i.accounts[0].status == "off").await;
    assert_eq!(i.accounts[0].changed, ["enabled", "auto_sync"]);
    let o = overlay_of(&h);
    assert_eq!(o.accounts["home"].enabled, Some(false));
    assert_eq!(o.accounts["home"].auto_sync, Some(false));
    h.act(MusicActionReq {
        account: Some("home".into()),
        ..action("account_reset")
    })
    .await
    .unwrap();
    h.info(|i| i.accounts[0].changed.is_empty()).await;
    assert!(overlay_of(&h).accounts.is_empty());
    // A config account can't be removed from the app.
    assert_eq!(
        h.act(MusicActionReq {
            account: Some("home".into()),
            ..action("account_remove")
        })
        .await,
        Err("in_config".into())
    );
    assert_eq!(
        h.act(on("account_enable", "nope", false)).await,
        Err("not_found".into())
    );
}

const PING_OK: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","type":"navidrome","serverVersion":"0.55.2"}}"#;
const PING_REFUSED: &str = r#"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}}"#;

/// The module with a fake server for sign-ins (`body` answers every
/// request) and a fake keyring.
fn start_signin(body: &'static str) -> (H, Arc<FakeStore>) {
    let src = Arc::new(FakeSource::lib());
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let host = TestHost::new(
        engine_deps(src.clone(), player.clone(), &clock, MprisMode::Off),
        dir.path().join("music"),
    );
    let store = Arc::new(FakeStore::default());
    let mut d = deps(src.clone(), &clock, host.clone());
    d.transport = fake_transport(move |_| json(body)).0;
    d.secrets = store.clone() as Arc<dyn SecretStore>;
    let bus = Bus::new();
    let rx = bus.subscribe();
    let task = spectra_rt::spawn(run(bus.clone(), config(true), d, dir.path().join("music")));
    (
        H {
            bus,
            rx,
            src,
            player,
            clock,
            dir,
            host,
            task,
        },
        store,
    )
}

fn form(name: &str) -> MusicAccountForm {
    MusicAccountForm {
        kind: "subsonic".into(),
        name: name.into(),
        url: "https://two.example.invalid".into(),
        username: Some("me".into()),
        password: Some("pw-two".into()),
        ..Default::default()
    }
}

fn add(f: MusicAccountForm) -> MusicActionReq {
    MusicActionReq {
        form: Some(Box::new(f)),
        ..action("account_add")
    }
}

#[spectra_rt::test]
async fn an_added_account_is_checked_stored_and_kept() {
    let (mut h, store) = start_signin(PING_OK);
    h.ready().await;
    // Taken and bad names fail before anything is asked.
    assert_eq!(h.act(add(form("home"))).await, Err("taken".into()));
    let mut bad = form("two");
    bad.url = "http://two.example.invalid".into();
    assert_eq!(h.act(add(bad)).await, Err("bad_url".into()));
    h.act(add(form("two"))).await.unwrap();
    let i = h
        .info(|i| i.signin.as_ref().is_some_and(|s| s.step == "done"))
        .await;
    let s = i.signin.unwrap();
    assert_eq!(s.account, "two");
    assert_eq!(s.server.as_deref(), Some("0.55.2"));
    assert_eq!(store.items.lock().unwrap()["music/two"], "pw-two");
    let o = overlay_of(&h);
    assert_eq!(o.added.len(), 1);
    assert_eq!(o.added[0].username.as_deref(), Some("me"));
    // Listed at once (the service then reloads on the file).
    let i = h.info(|i| i.accounts.len() == 2).await;
    assert_eq!(i.accounts[1].source, "app");
    // The secret never shows in the state.
    let json = serde_json::to_string(&i).unwrap();
    assert!(!json.contains("pw-two"));
}

#[spectra_rt::test]
async fn a_refused_password_stores_nothing() {
    let (mut h, store) = start_signin(PING_REFUSED);
    h.act(add(form("two"))).await.unwrap();
    let i = h
        .info(|i| i.signin.as_ref().is_some_and(|s| s.step == "error"))
        .await;
    assert_eq!(i.signin.unwrap().error.as_deref(), Some("auth"));
    assert!(store.items.lock().unwrap().is_empty());
    assert!(overlay_of(&h).added.is_empty());
    h.act(action("account_cancel")).await.unwrap();
    h.info(|i| i.signin.is_none()).await;
}

#[spectra_rt::test]
async fn signing_in_again_stores_the_new_password() {
    let (mut h, store) = start_signin(PING_OK);
    h.act(MusicActionReq {
        account: Some("home".into()),
        form: Some(Box::new(MusicAccountForm {
            password: Some("new-pw".into()),
            ..Default::default()
        })),
        ..action("account_login")
    })
    .await
    .unwrap();
    h.info(|i| i.signin.as_ref().is_some_and(|s| s.step == "done"))
        .await;
    assert_eq!(store.items.lock().unwrap()["music/home"], "new-pw");
    assert!(overlay_of(&h).added.is_empty(), "nothing added");
}

/// The module with the fake Audiobookshelf (books lb1/lb2, podcasts lp1).
fn start_abs() -> H {
    let src = Arc::new(FakeSource::lib());
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let host = TestHost::new(
        engine_deps(src.clone(), player.clone(), &clock, MprisMode::Off),
        dir.path().join("music"),
    );
    let (t, _) = fake_transport(crate::audiobookshelf::tests::server);
    let abs = crate::audiobookshelf::Abs::new("https://abs.example.invalid", "tok".into(), None, t)
        .named("books");
    let mut d = deps(src.clone(), &clock, host.clone());
    d.source = Some(Fixed(vec![(
        "books".into(),
        Arc::new(abs) as Arc<dyn Provider>,
    )]));
    let mut cfg: Config = toml::from_str(
        "enable = true\nexplicit = \"show\"\n[[accounts]]\nname = \"books\"\nkind = \"audiobookshelf\"\nurl = \"https://abs.example.invalid\"\n",
    )
    .unwrap();
    cfg.autoplay.enable = false;
    let bus = Bus::new();
    let rx = bus.subscribe();
    let task = spectra_rt::spawn(run(bus.clone(), cfg, d, dir.path().join("music")));
    H {
        bus,
        rx,
        src,
        player,
        clock,
        dir,
        host,
        task,
    }
}

fn mode(lib: &str, m: &str) -> MusicActionReq {
    MusicActionReq {
        account: Some("books".into()),
        library: Some(lib.into()),
        mode: Some(m.into()),
        ..action("library_mode")
    }
}

fn podcasts(i: &MusicInfo) -> (bool, u32) {
    (
        i.accounts[0].media.iter().any(|m| m == "podcast"),
        i.spoken.shows,
    )
}

#[spectra_rt::test]
async fn a_library_hidden_and_shown_again_comes_back() {
    // Podcasts must come back in the sidebar when moved from Hidden
    // to Mixed.
    let mut h = start_abs();
    h.info(|i| podcasts(i) == (true, 1) && i.spoken.books > 0)
        .await;
    h.act(mode("lp1", "hidden")).await.unwrap();
    h.info(|i| podcasts(i) == (false, 0)).await;
    h.act(mode("lp1", "mixed")).await.unwrap();
    h.info(|i| podcasts(i) == (true, 1)).await;
    // Apart: a space of its own, not in the merged count.
    h.act(mode("lp1", "hidden")).await.unwrap();
    h.info(|i| podcasts(i) == (false, 0)).await;
    h.act(mode("lp1", "apart")).await.unwrap();
    h.info(|i| {
        i.accounts[0].media.iter().any(|m| m == "podcast")
            && i.spoken
                .spaces
                .iter()
                .any(|s| s.id == "lp1" && s.count == 1)
    })
    .await;
    h.act(mode("lp1", "mixed")).await.unwrap();
    h.info(|i| podcasts(i) == (true, 1) && i.spoken.spaces.is_empty())
        .await;
    // Audiobooks too: both book libraries hidden, then one back.
    h.act(mode("lb1", "hidden")).await.unwrap();
    h.act(mode("lb2", "hidden")).await.unwrap();
    h.info(|i| i.spoken.books == 0 && !i.accounts[0].media.iter().any(|m| m == "audiobook"))
        .await;
    h.act(mode("lb1", "mixed")).await.unwrap();
    h.info(|i| i.spoken.books > 0 && i.accounts[0].media.iter().any(|m| m == "audiobook"))
        .await;
}

#[spectra_rt::test]
async fn test_connection_saves_nothing() {
    let (mut h, store) = start_signin(PING_OK);
    h.act(MusicActionReq {
        form: Some(Box::new(form("two"))),
        ..action("account_test")
    })
    .await
    .unwrap();
    let i = h
        .info(|i| i.check.as_ref().is_some_and(|c| c.step == "done"))
        .await;
    let c = i.check.unwrap();
    assert!(c.ok, "{c:?}");
    assert_eq!(c.account, "two");
    assert_eq!(c.server.as_deref(), Some("Navidrome 0.55.2"));
    assert!(store.items.lock().unwrap().is_empty(), "no keyring write");
    assert!(overlay_of(&h).added.is_empty(), "no account kept");
}
