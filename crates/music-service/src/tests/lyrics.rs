//! Lyrics: the Subsonic adapter against a fake server, the daemon
//! side against the fake library and a fake LRCLIB.

use super::*;
use crate::lyrics::Query;

fn q(id: &str) -> Query {
    Query {
        id: id.into(),
        artist: "Ann".into(),
        title: "Sea Song".into(),
        album: "Blue".into(),
        duration: 200,
    }
}

fn count(seen: &Seen, method: &str) -> usize {
    let m = format!("/rest/{method}?");
    seen.lock()
        .unwrap()
        .iter()
        .filter(|r| r.url.contains(&m))
        .count()
}

#[spectra_rt::test]
async fn subsonic_structured_lyrics_when_the_server_has_the_extension() {
    let (t, seen) = fake_transport(|req| {
        if req.url.contains("/rest/getOpenSubsonicExtensions?") {
            json(
                r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[{"name":"songLyrics","versions":[1]}]}}"#,
            )
        } else if req.url.contains("/rest/getLyricsBySongId?") {
            json(
                r#"{"subsonic-response":{"status":"ok","lyricsList":{"structuredLyrics":[
                  {"lang":"eng","synced":true,"offset":0,"line":[{"start":1000,"value":"one"},{"start":2500,"value":"two"}]}]}}}"#,
            )
        } else {
            json(r#"{"subsonic-response":{"status":"failed","error":{"code":0}}}"#)
        }
    });
    let c = client("", store(&[("music/home", "pw")]), t).await.unwrap();
    let l = c.lyrics_for(&q("s1")).await.unwrap();
    assert_eq!(l.len(), 1);
    assert!(l[0].synced && l[0].source == "server");
    assert_eq!(l[0].lines[1].start, Some(2500));
    assert!(seen.lock().unwrap().last().unwrap().url.ends_with("&id=s1"));
    c.lyrics_for(&q("s2")).await.unwrap();
    assert_eq!(count(&seen, "getOpenSubsonicExtensions"), 1, "asked once");
    assert_eq!(count(&seen, "getLyrics"), 0);
}

#[spectra_rt::test]
async fn subsonic_plain_lyrics_without_the_extension() {
    let (t, seen) = fake_transport(|req| {
        if req.url.contains("/rest/getOpenSubsonicExtensions?") {
            Response {
                status: 404,
                ..Default::default()
            }
        } else if req.url.contains("/rest/getLyrics?") && req.url.contains("title=Sea%20Song") {
            json(r#"{"subsonic-response":{"status":"ok","lyrics":{"value":"one\ntwo"}}}"#)
        } else {
            json(r#"{"subsonic-response":{"status":"ok","lyrics":{}}}"#)
        }
    });
    let c = client("", store(&[("music/home", "pw")]), t).await.unwrap();
    let l = c.lyrics_for(&q("s1")).await.unwrap();
    assert_eq!((l[0].synced, l[0].source.as_str()), (false, "server_plain"));
    assert_eq!(l[0].lines.len(), 2);
    let url = seen.lock().unwrap().last().unwrap().url.clone();
    assert!(url.ends_with("&artist=Ann&title=Sea%20Song"), "{url}");
    let mut other = q("s2");
    other.title = "Other".into();
    assert!(c.lyrics_for(&other).await.unwrap().is_empty());
    assert_eq!(count(&seen, "getOpenSubsonicExtensions"), 1);
}

#[spectra_rt::test]
async fn subsonic_lyrics_network_errors_are_not_remembered() {
    let fail = Arc::new(Mutex::new(true));
    let f = fail.clone();
    let t: Transport = Arc::new(move |req: Request| {
        let down = *f.lock().unwrap();
        Box::pin(async move {
            if down {
                return Err(NetError::Timeout);
            }
            Ok(if req.url.contains("getOpenSubsonicExtensions") {
                json(
                    r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[{"name":"songLyrics"}]}}"#,
                )
            } else {
                json(r#"{"subsonic-response":{"status":"ok","lyricsList":{}}}"#)
            })
        })
    });
    let c = client("", store(&[("music/home", "pw")]), t).await.unwrap();
    assert_eq!(c.lyrics_for(&q("s1")).await, Err(SourceError::Timeout));
    *fail.lock().unwrap() = false;
    assert_eq!(c.lyrics_for(&q("s1")).await, Ok(Vec::new()));
}

// ---- the daemon side ----

fn synced(text: &str, lang: Option<&str>) -> spectra_music_core::model::MusicLyrics {
    spectra_music_core::model::MusicLyrics {
        synced: true,
        source: "server".into(),
        lines: vec![spectra_music_core::model::MusicLyricLine {
            start: Some(1000),
            text: text.into(),
        }],
        lang: lang.map(Into::into),
    }
}

/// A daemon whose network is `net` (LRCLIB) and whose server has lyrics
/// for t1 only.
fn start_net(cfg: Config, net: Transport) -> H {
    let src = Arc::new(FakeSource::lib());
    src.lyrics.lock().unwrap().insert(
        "t1".into(),
        vec![synced("other", Some("qqq")), synced("one", Some("zzz"))],
    );
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let host = TestHost::new(
        engine_deps(src.clone(), player.clone(), &clock, MprisMode::Off),
        dir.path().join("music"),
    );
    boot(cfg, net, src, dir, clock, player, host)
}

fn boot(
    cfg: Config,
    net: Transport,
    src: Arc<FakeSource>,
    dir: tempfile::TempDir,
    clock: Arc<AtomicU64>,
    player: FakePlayer,
    host: Arc<TestHost>,
) -> H {
    let bus = Bus::new();
    let rx = bus.subscribe();
    let mut d = deps(src.clone(), &clock, host.clone());
    d.transport = net;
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

fn lyrics_calls(h: &H) -> u64 {
    h.src.lyrics_calls.load(Ordering::Relaxed)
}

/// A fake LRCLIB: synced lyrics for "Title t2", nothing else.
fn lrclib() -> (Transport, Seen) {
    fake_transport(|req| {
        assert!(
            req.url.starts_with("https://lrclib.invalid/api/"),
            "{}",
            req.url
        );
        if req.url.contains("/api/get?") && req.url.contains("track_name=Title%20t2") {
            json(r#"{"duration":100.0,"syncedLyrics":"[00:02.00]from lrclib"}"#)
        } else if req.url.contains("/api/get?") {
            Response {
                status: 404,
                ..Default::default()
            }
        } else {
            json("[]")
        }
    })
}

#[spectra_rt::test]
async fn lyrics_served_cached_and_offset() {
    let mut cfg = config(true);
    cfg.lyrics.offset_ms = 400;
    let mut h = start_net(cfg, no_net());
    let i = h.ready_info().await;
    assert_eq!(
        (
            i.lyrics.enable,
            i.lyrics.online,
            i.lyrics.look.as_str(),
            i.lyrics.offset_ms
        ),
        (true, false, "cover", 400)
    );
    let r = h.list("lyrics", Some("t1")).await;
    assert!(r.ok && r.items.is_empty() && r.kind == "lyrics", "{r:?}");
    let l = r.lyrics.unwrap();
    assert_eq!(
        l.lines[0].text, "other",
        "the first synced one (no locale match)"
    );
    assert_eq!(l.lines[0].start, Some(600), "offset applied");
    // Cached: the server is not asked again.
    let r = h.list("lyrics", Some("t1")).await;
    assert_eq!(r.lyrics.unwrap().lines[0].start, Some(600));
    assert_eq!(lyrics_calls(&h), 1);
    // None: null, and remembered.
    assert_eq!(h.list("lyrics", Some("t2")).await.lyrics, None);
    assert_eq!(h.list("lyrics", Some("t2")).await.lyrics, None);
    assert_eq!(lyrics_calls(&h), 2);
    // Other kinds carry no lyrics; a missing id is a bad request.
    assert_eq!(h.list("album", Some("a1")).await.lyrics, None);
    let r = h.list("lyrics", None).await;
    assert_eq!((r.ok, r.error.as_deref()), (false, Some("bad_request")));
}

#[spectra_rt::test]
async fn lyrics_from_lrclib_only_when_online() {
    let (net, seen) = lrclib();
    let mut h = start_net(config(true), net.clone());
    h.ready().await;
    assert_eq!(h.list("lyrics", Some("t2")).await.lyrics, None);
    assert!(seen.lock().unwrap().is_empty(), "offline by default");

    let mut cfg = config(true);
    cfg.lyrics.online = true;
    h.task.abort();
    let _ = h.task.await;
    let mut h = boot(cfg, net, h.src, h.dir, h.clock, h.player, h.host);
    h.ready().await;
    let r = h.list("lyrics", Some("t2")).await;
    let l = r
        .lyrics
        .expect("from lrclib: the cached none predates online");
    assert_eq!((l.source.as_str(), l.synced), ("lrclib", true));
    assert_eq!(l.lines[0].start, Some(2000));
    let url = seen.lock().unwrap()[0].url.clone();
    assert_eq!(
        url,
        "https://lrclib.invalid/api/get?artist_name=Artist&track_name=Title%20t2&album_name=Album&duration=100"
    );
    // The server's own lyrics win; LRCLIB is not asked for them.
    let n = seen.lock().unwrap().len();
    assert_eq!(
        h.list("lyrics", Some("t1")).await.lyrics.unwrap().source,
        "server"
    );
    assert_eq!(seen.lock().unwrap().len(), n);
}

#[spectra_rt::test]
async fn lyrics_hidden_while_sharing_and_off() {
    let mut h = start_net(config(true), no_net());
    h.ready().await;
    h.bus.publish(Event::Sharing(true));
    h.info(|i| i.hidden).await;
    let r = h.list("lyrics", Some("t1")).await;
    assert!(r.ok && r.lyrics.is_none());
    assert_eq!(lyrics_calls(&h), 0, "nothing fetched while hidden");

    let mut cfg = config(true);
    cfg.lyrics.enable = false;
    let mut h = start_net(cfg, no_net());
    let i = h.ready_info().await;
    assert!(!i.lyrics.enable);
    let r = h.list("lyrics", Some("t1")).await;
    assert!(r.ok && r.lyrics.is_none());
    assert_eq!(lyrics_calls(&h), 0);
}

#[spectra_rt::test]
async fn lyrics_errors_are_kinds_and_not_cached() {
    let mut h = start_net(config(true), no_net());
    h.ready().await;
    *h.src.fail.lock().unwrap() = Some(SourceError::Network);
    let r = h.list("lyrics", Some("t1")).await;
    assert_eq!((r.ok, r.error.as_deref()), (false, Some("network")));
    *h.src.fail.lock().unwrap() = None;
    assert!(h.list("lyrics", Some("t1")).await.lyrics.is_some());
}

#[spectra_rt::test]
async fn playing_track_lyrics_are_prefetched() {
    let mut h = start_net(config(true), no_net());
    h.ready().await;
    h.list("album", Some("a1")).await;
    h.act(MusicActionReq {
        items: vec!["t1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    h.wait_for("the prefetch", |h| lyrics_calls(h) == 1).await;
    assert!(h.list("lyrics", Some("t1")).await.lyrics.is_some());
    assert_eq!(lyrics_calls(&h), 1, "answered from the prefetch");
}

impl H {
    async fn ready_info(&mut self) -> MusicInfo {
        self.info(|i| i.status == "ok").await
    }
}
