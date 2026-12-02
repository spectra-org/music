//! The link to the player process: keeping it connected (and
//! started), stopping it, and when a running one is handed over.

use super::*;

/// Whether a player that said hello with link version `v` and `build` is
/// replaced by ours: another link version always; another build only
/// with `player_handover = "build"` (an unknown build never).
pub(crate) fn hand_over(v: u32, build: &str, ours: &str, mode: Handover) -> bool {
    let other_build = !build.is_empty() && !ours.is_empty() && build != ours;
    v != link::VERSION || (mode == Handover::Build && other_build)
}

/// The link id a request carries.
pub(super) fn link_id(m: &ToPlayer) -> Option<u64> {
    match m {
        ToPlayer::Act { id, .. }
        | ToPlayer::Play { id, .. }
        | ToPlayer::Add { id, .. }
        | ToPlayer::Queue { id } => Some(*id),
        _ => None,
    }
}

/// Keeps the daemon connected to the player: connects, and when none
/// answers starts one (while `may_spawn`; at once, then backing off to
/// `SPAWN_MAX` while starts don't last). `wake`: a request wants it now.
pub(super) async fn link_loop(
    host: Arc<dyn PlayerHost>,
    tx: UnboundedSender<Msg>,
    may_spawn: Arc<AtomicBool>,
    mut wake: UnboundedReceiver<()>,
) {
    let mut spawn_wait = SPAWN_FIRST;
    let mut spawned: Option<Instant> = None;
    loop {
        match host.connect().await {
            Ok(mut c) => {
                let up = Instant::now();
                if tx.send(Msg::LinkUp(c.tx)).is_err() {
                    return;
                }
                while let Some(m) = c.rx.recv().await {
                    if tx.send(Msg::Player(m)).is_err() {
                        return;
                    }
                }
                if tx.send(Msg::LinkDown).is_err() {
                    return;
                }
                if up.elapsed() >= LIVED {
                    spawn_wait = SPAWN_FIRST;
                    spawned = None;
                }
            }
            Err(_) => {
                let may = may_spawn.load(Ordering::Relaxed);
                if may && spawned.is_none_or(|t| t.elapsed() >= spawn_wait) {
                    if spawned.is_some() {
                        spawn_wait = (spawn_wait * 2).min(SPAWN_MAX);
                    }
                    spawned = Some(Instant::now());
                    if let Err(e) = host.spawn() {
                        eprintln!("music: the player did not start: {e}");
                    }
                }
                // Starting: look often; else now and then (one started by hand).
                let poll = if spawned.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                    Duration::from_millis(50)
                } else if may {
                    Duration::from_millis(500)
                } else {
                    Duration::from_secs(2)
                };
                spectra_rt::select! {
                    () = spectra_rt::time::sleep(poll) => {}
                    Some(()) = wake.recv() => {}
                }
            }
        }
    }
}

/// Music off or no account: a running player saves and quits.
pub(super) async fn stop_player(host: Arc<dyn PlayerHost>) {
    if let Ok(mut c) = host.connect().await {
        let _ = c.tx.send(ToPlayer::Hello { v: link::VERSION });
        let _ = c.tx.send(ToPlayer::Quit { handover: false });
        let _ = spectra_rt::time::timeout(Duration::from_secs(5), async {
            while c.rx.recv().await.is_some() {}
        })
        .await;
    }
}
