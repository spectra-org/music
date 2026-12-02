//! Playback: player failures, playing an album gapless, the audio rate,
//! prev, and scrobbles.

use super::*;

/// mpv missing (or gone): the state says error/player with the reason, nothing
/// pretends to play, a play is refused with `player`, and once the player is
/// back the current entry loads.
#[spectra_rt::test]
async fn player_failure_is_an_error_not_a_silent_pause() {
    let mut h = start(true);
    h.ready().await;
    h.act(MusicActionReq {
        album: Some("a1".into()),
        ..action("play")
    })
    .await
    .unwrap();
    h.player.send(PlayerEvent::Died(PlayerFail::NotFound));
    let i = h
        .info(|i| i.player_error.is_some() && !i.player.as_ref().unwrap().playing)
        .await;
    assert_eq!(
        (
            i.status.as_str(),
            i.error.as_deref(),
            i.player_error.as_deref()
        ),
        ("error", Some("player"), Some("not_found"))
    );
    h.player.take();
    assert_eq!(h.act(action("toggle")).await, Err("player".into()));
    // `next` without a req: the state shows the move, not playing.
    h.bus.publish(Event::MusicRequest {
        id: 0,
        request: Arc::new(MusicRequest::Action(action("next"))),
    });
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.index == 1))
        .await;
    assert!(!i.player.unwrap().playing);
    assert!(
        !h.player
            .take()
            .iter()
            .any(|c| matches!(c, PlayerCmd::Load { .. })),
        "nothing sent to a missing player"
    );
    // Back: the error clears and the current entry loads (toggle: playing).
    h.player.send(PlayerEvent::Ready);
    let i = h.info(|i| i.player_error.is_none()).await;
    assert_eq!((i.status.as_str(), i.error), ("ok", None));
    let cmds = h.cmds(1).await;
    assert!(
        matches!(&cmds[0], PlayerCmd::Load { paused: false, .. }),
        "{cmds:?}"
    );
}

#[spectra_rt::test]
async fn play_album_queue_and_gapless() {
    let mut h = start(true);
    h.ready().await;
    h.act(MusicActionReq {
        album: Some("a1".into()),
        start: Some(1),
        ..action("play")
    })
    .await
    .unwrap();
    let started = h.player.started.lock().unwrap().clone();
    assert_eq!(
        started,
        vec![Setup {
            headers: vec!["Authorization: Basic x".to_string()],
            volume: 100,
            audio_rate: 0,
        }]
    );
    let c = h.cmds(1).await;
    let PlayerCmd::Load {
        media,
        next,
        paused,
    } = &c[0]
    else {
        panic!("{c:?}")
    };
    assert!(!paused);
    assert!(media.url.ends_with("id=t2"));
    assert!(next.as_ref().unwrap().url.ends_with("id=t3"));
    let (t2, t3) = (media.token, next.as_ref().unwrap().token);
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.playing))
        .await;
    let p = i.player.unwrap();
    assert_eq!((p.index, p.count, p.track.id.as_str()), (1, 3, "home:t2"));
    assert_eq!(p.track.title, "Title t2");
    let q = h.list("queue", None).await;
    assert_eq!((q.items.len(), q.index), (3, Some(1)));
    // Gapless: mpv moved on to the queued next one.
    h.player.send(PlayerEvent::Started(t2));
    h.player.send(PlayerEvent::Started(t3));
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.index == 2))
        .await;
    assert_eq!(i.player.unwrap().track.id, "home:t3");
    let c = h.cmds(2).await;
    assert!(c.contains(&PlayerCmd::SetNext(None)), "{c:?}");
    // Nothing but the next on a join: no pause, seek or volume (each could
    // be heard at the join).
    assert!(
        c.iter().all(|x| matches!(x, PlayerCmd::SetNext(_))),
        "{c:?}"
    );
    // Only the next is set on the way: no Load (it would restart the output).
    assert!(
        !c.iter().any(|x| matches!(x, PlayerCmd::Load { .. })),
        "{c:?}"
    );
    assert!(
        matches!(&c[0], PlayerCmd::SetNext(Some(m)) if m.token == t3),
        "t2 started: t3 asked for again (kept queued by the player): {c:?}"
    );
    // The end: nothing next, repeat off.
    h.player.send(PlayerEvent::Idle);
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| !p.playing))
        .await;
    assert_eq!(i.player.unwrap().index, 2);
    // Toggle plays the last one again.
    h.act(action("toggle")).await.unwrap();
    let c = h.cmds(1).await;
    assert!(matches!(&c[0], PlayerCmd::Load { media, .. } if media.url.ends_with("id=t3")));
}

/// `[music] audio_rate` reaches mpv's setup; a new one (a config reload)
/// starts mpv again with it once nothing is loaded.
#[spectra_rt::test]
async fn audio_rate_reaches_the_player() {
    let cfg = |audio_rate| Config {
        audio_rate,
        ..config(true)
    };
    let mut h = start_with(cfg(48_000), MprisMode::Off);
    h.ready().await;
    let play = MusicActionReq {
        album: Some("a1".into()),
        ..action("play")
    };
    h.act(play.clone()).await.unwrap();
    h.cmds(1).await;
    let rates = |h: &H| -> Vec<u32> {
        h.player
            .started
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.audio_rate)
            .collect()
    };
    assert_eq!(rates(&h), vec![48_000]);
    h.act(action("stop")).await.unwrap();
    let mut h = h.restart(cfg(0)).await;
    h.ready().await;
    h.act(play).await.unwrap();
    h.wait_for("mpv started again", |h| rates(h).len() == 2)
        .await;
    assert_eq!(rates(&h), vec![48_000, 0]);
}

#[spectra_rt::test]
async fn prev_restarts_after_3_s() {
    let mut h = start(true);
    h.ready().await;
    h.act(MusicActionReq {
        album: Some("a1".into()),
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
    spectra_rt::time::sleep(Duration::from_millis(50)).await;
    h.clock.fetch_add(10_000, Ordering::Relaxed);
    h.act(action("prev")).await.unwrap();
    let c = h.cmds(1).await;
    assert!(c.contains(&PlayerCmd::Seek(0.0)), "{c:?}");
    h.act(action("prev")).await.unwrap();
    let c = h.cmds(1).await;
    assert!(
        matches!(c.last(), Some(PlayerCmd::Load { media, .. }) if media.url.ends_with("id=t1")),
        "{c:?}"
    );
}

#[spectra_rt::test(paused)]
async fn scrobbles_now_playing_then_at_half() {
    let mut h = start(true);
    h.ready().await;
    h.act(MusicActionReq {
        album: Some("a1".into()),
        ..action("play")
    })
    .await
    .unwrap();
    let c = h.cmds(1).await;
    let PlayerCmd::Load { media, .. } = &c[0] else {
        panic!()
    };
    h.player.send(PlayerEvent::Started(media.token));
    spectra_rt::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        *h.src.scrobbles.lock().unwrap(),
        vec![("t1".to_string(), false)]
    );
    // 100 s track: half is 50 s of listening; a pause doesn't count.
    spectra_rt::time::sleep(Duration::from_secs(20)).await;
    h.act(action("pause")).await.unwrap();
    spectra_rt::time::sleep(Duration::from_secs(100)).await;
    assert_eq!(h.src.scrobbles.lock().unwrap().len(), 1);
    h.act(action("resume")).await.unwrap();
    spectra_rt::time::sleep(Duration::from_secs(27)).await;
    assert_eq!(h.src.scrobbles.lock().unwrap().len(), 1);
    spectra_rt::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        *h.src.scrobbles.lock().unwrap(),
        vec![("t1".to_string(), false), ("t1".to_string(), true)]
    );
}
