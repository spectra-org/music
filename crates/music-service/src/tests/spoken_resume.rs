//! Resuming a book: smart rewind by the pause's length (virtual clock),
//! the provider's position when another device listened since (on resume
//! and while paused), this device's when it is the newer, and a stale
//! position never sent over a newer one. Music resumes as it was.

use std::sync::atomic::Ordering;

use spectra_music_core::model::MediaKind;

use super::spoken::start_abs_on;
use super::*;
use crate::tests::fake_net::json;

/// Another device's progress of b1 (position, lastUpdate ms); none: the
/// fake's own (12.5 s, long ago).
static REMOTE: Mutex<Option<(f64, u64)>> = Mutex::new(None);

fn server(req: &Request) -> Response {
    let path = req.url.split('?').next().unwrap_or("");
    let remote = *REMOTE.lock().unwrap();
    match remote {
        Some((pos, at))
            if path.ends_with("/api/me/progress/b1") && req.method == crate::http::Method::Get =>
        {
            json(&format!(
                r#"{{"id":"p-b1","libraryItemId":"b1","currentTime":{pos},"duration":100,"isFinished":false,"lastUpdate":{at}}}"#
            ))
        }
        Some((pos, at)) if path.ends_with("/api/me") => json(&format!(
            r#"{{"mediaProgress":[{{"libraryItemId":"b1","currentTime":{pos},"duration":100,"isFinished":false,"lastUpdate":{at}}}]}}"#
        )),
        _ => crate::audiobookshelf::tests::server(req),
    }
}

fn seeks(c: &[PlayerCmd]) -> Vec<f64> {
    c.iter()
        .filter_map(|c| match c {
            PlayerCmd::Seek(p) => Some(*p),
            _ => None,
        })
        .collect()
}

impl H {
    fn now(&self) -> u64 {
        self.clock.load(Ordering::Relaxed)
    }

    fn later(&self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::Relaxed);
    }

    /// Resumed: every command up to the unpause.
    async fn resumed(&self) -> Vec<PlayerCmd> {
        let mut out = Vec::new();
        timeout(WAIT, async {
            while !out.contains(&PlayerCmd::Pause(false)) {
                out.extend(self.player.take());
                spectra_rt::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("not resumed: {out:?}"));
        out
    }

    async fn paused_at(&mut self, at: f64) {
        self.act(MusicActionReq {
            position: Some(at),
            ..action("seek")
        })
        .await
        .unwrap();
        self.act(action("pause")).await.unwrap();
        self.cmds(2).await;
    }
}

#[spectra_rt::test(paused)]
async fn a_book_resumes_rewound_and_follows_other_devices() {
    let (mut h, seen) = start_abs_on(server, Vec::new(), Vec::new());
    h.synced().await;
    h.act(MusicActionReq {
        items: vec!["abs:b1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    let c = h.cmds(1).await;
    let Some(PlayerCmd::Load { media, .. }) =
        c.iter().find(|c| matches!(c, PlayerCmd::Load { .. }))
    else {
        panic!("{c:?}")
    };
    h.player.send(PlayerEvent::Started(media.token));
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.playing))
        .await;
    assert_eq!(i.player.unwrap().track.media, MediaKind::Audiobook);

    // Ten minutes paused: 10 s back. The provider's (older) 12.5 s stays.
    h.paused_at(90.0).await;
    // Kept for a restart: the rewind then counts from the pause.
    let paused = h.now();
    h.wait_for("the pause saved", |h| {
        engine::load_raw(&h.dir.path().join("music")).and_then(|s| s.paused_at) == Some(paused)
    })
    .await;
    h.later(600_000);
    h.act(action("toggle")).await.unwrap();
    let c = h.resumed().await;
    assert_eq!(seeks(&c), [80.0], "{c:?}");

    // Paused 5 s into chapter 2 for an hour: its start, never chapter 1.
    h.paused_at(45.0).await;
    h.later(3_600_000);
    h.act(action("toggle")).await.unwrap();
    assert_eq!(seeks(&h.resumed().await), [40.0]);

    // Another device listened on to 70 s a minute ago: there, 5 s back.
    h.paused_at(50.0).await;
    h.later(120_000);
    *REMOTE.lock().unwrap() = Some((70.0, h.now()));
    h.later(60_000);
    h.act(action("toggle")).await.unwrap();
    assert_eq!(seeks(&h.resumed().await), [70.0, 65.0]);

    // While paused: the next read moves it, the store follows.
    h.paused_at(66.0).await;
    h.later(10_000);
    *REMOTE.lock().unwrap() = Some((85.0, h.now()));
    spectra_rt::time::sleep(Duration::from_secs(61)).await;
    let c = h.cmds(1).await;
    assert_eq!(seeks(&c), [85.0], "{c:?}");
    let r = h.list("book", Some("abs:b1")).await;
    let Some(MusicItem::Book(b)) = &r.head else {
        panic!("{r:?}")
    };
    assert_eq!(b.progress.as_ref().map(|p| p.position), Some(85.0));

    // Paused here long ago, another device later: stopping never sends
    // this device's older position over it.
    h.later(60_000);
    *REMOTE.lock().unwrap() = Some((95.0, h.now()));
    h.later(10_000);
    h.act(action("stop")).await.unwrap();
    h.wait_for("session close", |_| {
        seen.lock()
            .unwrap()
            .iter()
            .any(|r| r.url.contains("/api/session/sess1/close"))
    })
    .await;
    let close = seen
        .lock()
        .unwrap()
        .iter()
        .rfind(|r| r.url.contains("/api/session/sess1/close"))
        .cloned()
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(close.body.as_deref().unwrap()).unwrap();
    assert_eq!(body["currentTime"], 95.0);
    *REMOTE.lock().unwrap() = None;
}

/// Music has no smart rewind: an hour's pause resumes where it was.
#[spectra_rt::test]
async fn music_resumes_where_it_was() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(1, 42.0).await;
    h.act(action("pause")).await.unwrap();
    h.cmds(1).await;
    h.later(3_600_000);
    h.act(action("toggle")).await.unwrap();
    assert_eq!(h.cmds(1).await, vec![PlayerCmd::Pause(false)]);
}
