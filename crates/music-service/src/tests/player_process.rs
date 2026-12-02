//! The player in its own process: daemon restarts leave it alone, a crash
//! restarts it paused, quit and off stop it, its position is saved, starts back off.

use super::*;

impl H {
    /// Plays the album from `start`, started in mpv at `at` seconds.
    pub(super) async fn playing_at(&mut self, start: usize, at: f64) {
        self.act(MusicActionReq {
            album: Some("a1".into()),
            start: Some(start),
            ..action("play")
        })
        .await
        .unwrap();
        self.cmds(1).await;
        self.player.send(PlayerEvent::Started(start as u64 + 1));
        self.player.send(PlayerEvent::Position(at));
        self.info(|i| {
            i.player
                .as_ref()
                .is_some_and(|p| p.playing && p.position > at - 1.0)
        })
        .await;
    }

    pub(super) fn saved(&self) -> engine::Saved {
        engine::load_saved(&self.dir.path().join("music"))
    }
}

/// A daemon restart or config reload leaves the player alone: the state is
/// back as it was, nothing is loaded again (playback never stops).
#[spectra_rt::test]
async fn daemon_restart_keeps_the_player() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(1, 42.0).await;
    h.act(action("pause")).await.unwrap();
    h.cmds(1).await;
    let mut h = h.restart(config(true)).await;
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.count == 3))
        .await;
    let p = i.player.unwrap();
    assert_eq!(
        (p.index, p.playing, p.track.id.as_str()),
        (1, false, "home:t2")
    );
    assert!((p.position - 42.0).abs() < 0.5, "{}", p.position);
    assert_eq!(h.host.spawns(), 1, "the running player was found");
    h.act(action("toggle")).await.unwrap();
    let cmds = h.cmds(1).await;
    assert_eq!(
        cmds,
        vec![PlayerCmd::Pause(false)],
        "the same mpv carries on"
    );
    let q = h.list("queue", None).await;
    assert_eq!((q.items.len(), q.index), (3, Some(1)));
}

/// A crashed player is started again and is back paused where it was.
#[spectra_rt::test]
async fn crashed_player_restarts_paused_where_it_was() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(1, 42.0).await;
    h.host.kill();
    h.wait_for("a new player", |h| h.host.spawns() == 2).await;
    let i = h
        .info(|i| {
            i.player
                .as_ref()
                .is_some_and(|p| p.count == 3 && !p.playing)
        })
        .await;
    let p = i.player.unwrap();
    assert_eq!((p.index, p.track.id.as_str()), (1, "home:t2"));
    assert!((p.position - 42.0).abs() < 0.5, "{}", p.position);
    h.player.take();
    h.act(action("toggle")).await.unwrap();
    let cmds = h.cmds(1).await;
    assert!(
        matches!(&cmds[0], PlayerCmd::Load { media, paused: false, .. }
            if media.url.ends_with("id=t2") && (media.start - 42.0).abs() < 0.5),
        "{cmds:?}"
    );
}

/// `spectra music quit`: the player saves (paused) and goes; the daemon
/// doesn't start it again until a play asks for it.
#[spectra_rt::test]
async fn quit_stops_until_the_next_play() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(0, 10.0).await;
    let mut c = h.host.connect().await.unwrap();
    c.tx.send(ToPlayer::Quit { handover: false }).unwrap();
    timeout(WAIT, async { while c.rx.recv().await.is_some() {} })
        .await
        .expect("closed");
    h.info(|i| i.player.is_none()).await;
    let s = h.saved();
    assert!(!s.playing && !s.handover && s.position >= 9.5);
    spectra_rt::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.host.spawns(), 1, "not started again by itself");
    h.player.take();
    h.act(action("toggle")).await.unwrap();
    assert_eq!(h.host.spawns(), 2);
    let cmds = h.cmds(1).await;
    assert!(
        matches!(&cmds[0], PlayerCmd::Load { media, paused: false, .. }
            if media.url.ends_with("id=t1") && media.start >= 9.5),
        "{cmds:?}"
    );
}

/// Music turned off (or the account removed): the player is told to quit.
#[spectra_rt::test]
async fn disabled_stops_the_player() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(0, 10.0).await;
    let h = h.restart(config(false)).await;
    h.wait_for("the player gone", |h| !h.host.alive()).await;
    assert!(!h.saved().playing);
    spectra_rt::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.host.spawns(), 1);
}

/// While playing the position is saved every few seconds (a crash loses
/// at most that much).
#[spectra_rt::test(paused)]
async fn position_saved_every_few_seconds_while_playing() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(0, 0.0).await;
    // Started and Position are in.
    spectra_rt::time::sleep(Duration::from_millis(10)).await;
    h.clock.fetch_add(6_000, Ordering::Relaxed);
    spectra_rt::time::sleep(Duration::from_secs(6)).await;
    let s = h.saved();
    assert!(s.playing && !s.handover);
    assert!((s.position - 6.0).abs() < 0.5, "{}", s.position);
}

/// No player comes up: starts back off (1, 2, 4 s …).
#[spectra_rt::test(paused)]
async fn player_starts_back_off() {
    struct Never(AtomicU64);
    impl PlayerHost for Never {
        fn connect(&self) -> BoxFuture<'_, std::io::Result<Conn>> {
            Box::pin(async { Err(std::io::ErrorKind::ConnectionRefused.into()) })
        }
        fn spawn(&self) -> std::io::Result<()> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }
    let host = Arc::new(Never(AtomicU64::new(0)));
    let d = tempfile::tempdir().unwrap();
    let mut deps = bare_deps(Arc::new(FakeSource::lib()), d.path());
    deps.host = host.clone();
    let bus = Bus::new();
    let _t = spectra_rt::spawn(run(bus.clone(), config(true), deps, d.path().join("music")));
    spectra_rt::time::sleep(Duration::from_millis(9_500)).await;
    // At 0, 1, 3 and 7 s; the next at 15.
    assert_eq!(host.0.load(Ordering::Relaxed), 4);
}
