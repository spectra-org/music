//! Handover: a new player takes over without a gap, the policy,
//! another link version over the real socket, one player per socket.

use super::*;

/// A handover (a player of another build making way) carries on playing
/// in the new one, from the saved position.
#[spectra_rt::test]
async fn handover_carries_on() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(0, 10.0).await;
    let c = h.host.connect().await.unwrap();
    c.tx.send(ToPlayer::Quit { handover: true }).unwrap();
    h.wait_for("a new player", |h| h.host.spawns() == 2).await;
    h.takes_over_without_a_gap().await;
}

impl H {
    /// After a handover while playing at 10 s: the new player loads
    /// paused where the old one is; the old one plays on (no Stop) until mpv
    /// has the stream, then the new one seeks, plays, and the old one stops.
    async fn takes_over_without_a_gap(&mut self) {
        let mut cmds = Vec::new();
        timeout(WAIT, async {
            while !cmds.iter().any(|c| matches!(c, PlayerCmd::Load { .. })) {
                cmds.extend(self.player.take());
                spectra_rt::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("no load: {cmds:?}"));
        let loads: Vec<_> = cmds
            .iter()
            .filter(|c| matches!(c, PlayerCmd::Load { .. }))
            .collect();
        assert!(
            matches!(loads[0], PlayerCmd::Load { media, paused: true, .. }
                if media.url.ends_with("id=t1") && media.start >= 9.5),
            "{cmds:?}"
        );
        assert!(!cmds.contains(&PlayerCmd::Stop), "the old one plays on");
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        assert!(!self.player.take().contains(&PlayerCmd::Stop));
        self.player.send(PlayerEvent::Restarted);
        let mut after = Vec::new();
        timeout(WAIT, async {
            while !after.contains(&PlayerCmd::Stop) {
                after.extend(self.player.take());
                spectra_rt::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("the old one never stopped: {after:?}"));
        assert!(
            after
                .iter()
                .any(|c| matches!(c, PlayerCmd::Seek(p) if *p >= 9.5)),
            "{after:?}"
        );
        assert!(after.contains(&PlayerCmd::Pause(false)), "{after:?}");
        assert!(!self.dir.path().join("music/handover.wait").exists());
    }
}

/// mpv reports `pause` late: the value from before the paused load can
/// arrive after it, and the load's own one after `playback-restart`. The new
/// player plays on all the same.
#[spectra_rt::test]
async fn handover_ignores_late_pause_reports() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(0, 10.0).await;
    let c = h.host.connect().await.unwrap();
    c.tx.send(ToPlayer::Quit { handover: true }).unwrap();
    h.wait_for("a new player", |h| h.host.spawns() == 2).await;
    let mut cmds = Vec::new();
    timeout(WAIT, async {
        while !cmds.iter().any(|c| matches!(c, PlayerCmd::Load { .. })) {
            cmds.extend(h.player.take());
            spectra_rt::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the paused load");
    h.player.send(PlayerEvent::Paused(false));
    h.player.send(PlayerEvent::Restarted);
    h.player.send(PlayerEvent::Paused(true));
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    assert!(h.player.take().contains(&PlayerCmd::Pause(false)));
    h.player.send(PlayerEvent::Paused(false));
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    // It plays: a toggle pauses.
    h.act(action("toggle")).await.unwrap();
    assert!(h.player.take().contains(&PlayerCmd::Pause(true)));
}

/// A switch asks for more than one take-over within a second: one that comes
/// while the new player still loads paused hands the playing on, too.
#[spectra_rt::test]
async fn handover_while_preloading_keeps_playing() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(0, 10.0).await;
    let c = h.host.connect().await.unwrap();
    c.tx.send(ToPlayer::Quit { handover: true }).unwrap();
    h.wait_for("a new player", |h| h.host.spawns() == 2).await;
    let mut cmds = Vec::new();
    timeout(WAIT, async {
        while !cmds.iter().any(|c| matches!(c, PlayerCmd::Load { .. })) {
            cmds.extend(h.player.take());
            spectra_rt::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the paused load");
    let c = h.host.connect().await.unwrap();
    c.tx.send(ToPlayer::Quit { handover: true }).unwrap();
    h.wait_for("a third player", |h| h.host.spawns() == 3).await;
    h.takes_over_without_a_gap().await;
}

/// A rebuild doesn't replace the player; another link version does,
/// and another build only with `player_handover = "build"`.
#[test]
fn handover_policy() {
    use crate::config::Handover;
    use crate::link::VERSION;
    use crate::run::hand_over;
    assert!(!hand_over(VERSION, "b1", "b2", Handover::Link));
    assert!(hand_over(VERSION, "b1", "b2", Handover::Build));
    assert!(!hand_over(VERSION, "b1", "b1", Handover::Build));
    assert!(
        !hand_over(VERSION, "", "b2", Handover::Build),
        "unknown build"
    );
    assert!(hand_over(VERSION + 1, "b1", "b1", Handover::Link));
}

/// `spectra music restart`: a new player takes over and carries on.
#[spectra_rt::test]
async fn player_restart_hands_over_and_carries_on() {
    let mut h = start(true);
    h.ready().await;
    h.playing_at(0, 10.0).await;
    h.act(action("player_restart")).await.unwrap();
    h.wait_for("a new player", |h| h.host.spawns() == 2).await;
    h.takes_over_without_a_gap().await;
}

/// Over the real socket: a player of another link version is told to
/// hand over; the daemon then starts its own, which resumes from
/// player.json (paused: not a handover save) and reports its state.
#[spectra_rt::test]
async fn other_link_version_hands_over_over_the_socket() {
    use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
    let d = tempfile::tempdir().unwrap();
    let sock = d.path().join("p.sock");
    let music = d.path().join("music");
    std::fs::create_dir_all(&music).unwrap();
    let saved = engine::Saved {
        queue: vec![crate::link::WireTrack::of(&track("t2", "a1", 100))],
        position: 33.0,
        playing: true,
        saved_at: 1_000_000,
        ..Default::default()
    };
    std::fs::write(
        music.join("player.json"),
        serde_json::to_string(&saved).unwrap(),
    )
    .unwrap();
    // The old player.
    let old = spectra_rt::net::UnixListener::bind(&sock).unwrap();
    let src = Arc::new(FakeSource::lib());
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let edeps = engine_deps(src.clone(), player.clone(), &clock, MprisMode::Off);
    let spawns = Arc::new(AtomicU64::new(0));
    let host = Arc::new(crate::link::SocketHost {
        socket: sock.clone(),
        spawn: Box::new({
            let (sock, music, spawns) = (sock.clone(), music.clone(), spawns.clone());
            move || {
                spawns.fetch_add(1, Ordering::Relaxed);
                let (sock, music, edeps) = (sock.clone(), music.clone(), edeps.clone());
                spectra_rt::spawn(async move {
                    if let Ok(Some(b)) = engine::claim(&sock, Duration::from_secs(3)).await {
                        let _ = engine::serve(b, edeps, music, std::future::pending()).await;
                    }
                });
                Ok(())
            }
        }),
    });
    let bus = Bus::new();
    let mut rx = bus.subscribe();
    let _t = spectra_rt::spawn(run(
        bus.clone(),
        config(true),
        deps(src, &clock, host),
        music.clone(),
    ));
    let (s, _) = timeout(WAIT, old.accept()).await.unwrap().unwrap();
    let mut lines = BufReader::new(s.clone()).lines();
    let mut w = s;
    assert_eq!(
        lines.next_line().await.unwrap().unwrap(),
        r#"{"t":"hello","v":2}"#
    );
    w.write_all(b"{\"t\":\"hello\",\"v\":0,\"pid\":1}\n")
        .await
        .unwrap();
    let quit = timeout(WAIT, async {
        loop {
            let l = lines.next_line().await.unwrap().unwrap();
            if l.contains("quit") {
                return l;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(quit, r#"{"t":"quit","handover":true}"#);
    drop((w, lines, old));
    let _ = std::fs::remove_file(&sock);
    let i = timeout(WAIT, async {
        loop {
            if let Ok(Event::MusicInfoChanged(i)) = rx.recv().await
                && i.player.is_some()
            {
                return i;
            }
        }
    })
    .await
    .expect("the new player's state");
    let p = i.player.clone().unwrap();
    assert_eq!((p.track.id.as_str(), p.playing), ("t2", false));
    assert!((p.position - 33.0).abs() < 0.5);
    assert_eq!(spawns.load(Ordering::Relaxed), 1);
    // The second instance finds the first.
    assert!(
        engine::claim(&sock, Duration::ZERO)
            .await
            .unwrap()
            .is_none()
    );
    // `spectra music quit` over the socket.
    assert!(crate::link::quit(&sock).await.unwrap());
}

/// One player per socket: a second claim fails while the first holds it;
/// a dead one's file is taken over.
#[spectra_rt::test]
async fn one_player_per_socket() {
    let d = tempfile::tempdir().unwrap();
    let sock = d.path().join("p.sock");
    let first = engine::claim(&sock, Duration::ZERO).await.unwrap().unwrap();
    assert!(
        engine::claim(&sock, Duration::ZERO)
            .await
            .unwrap()
            .is_none()
    );
    // A crash: the lock goes with the process, the file stays.
    let (listener, release) = first.into_parts();
    drop((listener, release));
    assert!(sock.exists(), "a dead player's file");
    // (A wait: a process forked meanwhile by another test holds the lock,
    // or the listener (a connect then answers), for a moment until its exec.)
    let mut again = None;
    for _ in 0..20 {
        again = engine::claim(&sock, Duration::from_millis(100))
            .await
            .unwrap();
        if again.is_some() {
            break;
        }
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(again.is_some());
    assert!(
        !crate::link::quit(&d.path().join("none.sock"))
            .await
            .unwrap()
    );
}
