//! The music service: `spectra-music serve`. One process owns
//! everything music: the library side (`run`: account, store, sync, covers,
//! lyrics) and the player engine (`engine`: queue, mpv, MPRIS, scrobbles),
//! and answers clients on its socket (`clients`, music-core's `protocol`).
//! It works without Spectra; the Spectra daemon is one client among others.
//!
//! - One per socket: a second exits, unless it is told to take over
//!   (`--take-over`), when the running one hands over (080: no gap).
//! - A `spectra player` from before 083 hands over to it at start.
//! - Config: music.toml or Spectra's `[music]` (`config::source`), watched;
//!   a valid change restarts the library side only (playback goes on).
//! - Stops on `quit` (a client, SIGTERM/SIGINT); with nothing to play (music
//!   off or no account) once no client was connected for `IDLE`.

mod clients;
mod notify;
mod slot;
mod takeover;
mod theme;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use spectra_music_core::config::{self, Config, Source};
use spectra_music_core::protocol::{self, ServerMsg};
use spectra_rt::sync::{mpsc, watch as wch};
use spectra_rt::time::Instant;

use crate::engine::{self, Linger};
use crate::hub::{Bus, Event};
use crate::link::PlayerHost;
use crate::run;
pub use clients::Ctl;

/// With nothing to play and no client, the service ends after this.
const IDLE: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(500);

pub struct Opts {
    pub socket: PathBuf,
    /// The 075 player's socket, taken over at start.
    pub legacy: Option<PathBuf>,
    /// `<state>/music`.
    pub dir: PathBuf,
    pub take_over: bool,
    /// With `take_over` (108 addendum): the pid it was asked to replace.
    pub replaces: Option<u32>,
    pub engine: engine::Deps,
    /// The library side's deps around the engine.
    pub deps: Box<dyn Fn(Arc<dyn PlayerHost>) -> run::Deps + Send>,
    /// Where the config is now (looked at every tick).
    pub source: Box<dyn Fn() -> Source + Send>,
    pub shutdown: Pin<Box<dyn Future<Output = ()>>>,
}

fn playable(c: &Config) -> bool {
    c.enable && !c.accounts.is_empty()
}

/// Loads the config, logging what is wrong (the defaults then: off), with
/// the app's account changes merged in (100, `<dir>/accounts.json`).
fn load(src: &Source, dir: &std::path::Path) -> Option<Config> {
    match config::load(src) {
        Ok(mut c) => {
            // 106 fix: the service is the installed app; a config that does
            // not set `enable` means on (a fresh install opens Add account).
            if !c.enable_set {
                c.enable = true;
            }
            let path = dir.join(config::overlay::FILE);
            let mut ov = config::overlay::load(&path);
            // music.toml's accounts move into the app once; never
            // over a file that could not be read.
            let used = config::overlay::used_before(dir);
            let readable = spectra_accounts::store::read(&path).is_ok();
            let adopted = readable
                .then(|| config::overlay::adopt(&mut ov, &c.accounts, used))
                .flatten();
            // Accounts the config had already lost by then come back from
            // its earlier copies (*.hm-backup), once (106 fix).
            let restored = (readable && !ov.restored)
                .then(|| {
                    let e = config::overlay::earlier(src);
                    config::overlay::restore(&mut ov, &c.accounts, &e, used)
                })
                .flatten();
            if adopted.is_some() || restored.is_some() {
                match config::overlay::save(&path, &ov) {
                    Err(e) => eprintln!("music: {}: {e}", path.display()),
                    Ok(()) => {
                        let names = adopted.unwrap_or_default();
                        let back = restored.unwrap_or_default();
                        for l in [
                            spectra_accounts::adopt::log_line("music", &names, "music.toml"),
                            spectra_accounts::adopt::restore::log_line("music", &back),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            eprintln!("{l}");
                        }
                    }
                }
            }
            Some(config::overlay::applied(&c, &ov))
        }
        Err(e) => {
            eprintln!("music: config: {e:#}");
            None
        }
    }
}

/// Claims the socket; with `take_over`, a running service hands over first.
async fn claim(
    socket: &Path,
    take_over: bool,
    replaces: Option<u32>,
) -> anyhow::Result<Option<engine::Bound>> {
    let wait = Duration::from_secs(3);
    if !take_over {
        return Ok(engine::claim(socket, wait).await?);
    }
    // One take-over at a time (108 addendum): a switch, the daemon and the
    // shell may each ask for one within a second. Also a free socket is only
    // taken in turn: the one asking the old service to go gets it.
    let _turn = takeover::Turn::wait(socket).await?;
    if let Some(want) = replaces
        && let Some(now) = takeover::holder_pid(socket).await
        && now != want
    {
        eprintln!("music: {want} was replaced already (by {now}); nothing to hand over");
        return Ok(None);
    }
    if let Some(b) = engine::claim(socket, Duration::ZERO).await? {
        return Ok(Some(b));
    }
    // Under the systemd unit: this one becomes its main process first.
    notify::become_main().await;
    takeover::older_service(socket).await;
    Ok(engine::claim(socket, Duration::from_secs(5)).await?)
}

pub async fn serve(mut o: Opts) -> anyhow::Result<()> {
    let Some(bound) = claim(&o.socket, o.take_over, o.replaces).await? else {
        eprintln!("music: one is already running ({})", o.socket.display());
        return Ok(());
    };
    eprintln!(
        "music: service {} on {}",
        std::process::id(),
        o.socket.display()
    );
    if let Some(l) = &o.legacy {
        takeover::legacy_player(l).await;
    }
    let (listener, release) = bound.into_parts();
    let bus = Bus::new();
    let (ended_tx, mut ended) = mpsc::unbounded_channel::<Option<Linger>>();
    let slot = Arc::new(slot::Slot::new(o.engine.clone(), o.dir.clone(), ended_tx));
    let (state_tx, state_rx) = wch::channel(clients::Shared::default());
    let (ctl_tx, mut ctl) = mpsc::unbounded_channel::<Ctl>();
    let sharing = Arc::new(AtomicBool::new(false));
    // Which build this is: clients replace another install.
    let me = spectra_music_core::launch::Build::running();
    let ctx = Arc::new(clients::Ctx {
        bus: bus.clone(),
        state: state_rx,
        ctl: ctl_tx,
        sharing: sharing.clone(),
        hello: protocol::line(&ServerMsg::Hello {
            version: protocol::VERSION,
            pid: std::process::id(),
            build: me.id,
            exe: me.exe,
        }),
        clients: Default::default(),
    });
    let server = spectra_rt::spawn(clients::serve(listener, ctx.clone()));
    // The state for clients: the library side's, numbered by generation.
    let mut info_rx = bus.subscribe();
    let state_pump = {
        let state_tx = state_tx.clone();
        spectra_rt::spawn(async move {
            use spectra_rt::sync::broadcast::error::RecvError;
            loop {
                match info_rx.recv().await {
                    Ok(Event::MusicInfoChanged(i)) => state_tx.send_modify(|s| s.info = Some(i)),
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return,
                }
            }
        })
    };

    let host: Arc<dyn PlayerHost> = Arc::new(slot::Host(slot.clone()));
    let mut src = (o.source)();
    let mut cfg = load(&src, &o.dir).unwrap_or_default();
    let mut watch =
        spectra_servicekit::watch::Watch::new(src.clone(), Some(o.dir.join(config::overlay::FILE)));
    let schemes = spectra_music_core::paths::config_dir(&spectra_music_core::paths::env)
        .map(|d| d.join("schemes"));
    let start = |cfg: &Config, generation: u64| {
        // 086: ids scoped by account, once (the first account's).
        let did = crate::migrate::run(&o.dir, cfg.accounts.first().map(|a| a.name.as_str()));
        if !did.is_empty() {
            eprintln!(
                "music: state upgraded for 086 (ids by account): {}",
                did.join(", ")
            );
        }
        theme::write(cfg, &o.dir, schemes.clone());
        state_tx.send_modify(|s| s.generation = generation);
        let t = spectra_rt::spawn(run::run(
            bus.clone(),
            cfg.clone(),
            (o.deps)(host.clone()),
            o.dir.clone(),
        ));
        bus.publish(Event::Sharing(sharing.load(Ordering::Relaxed)));
        t
    };
    let mut generation = 0;
    let mut worker = start(&cfg, generation);
    let mut quitting: Option<bool> = None;
    let mut linger = None;
    let mut alone_since: Option<Instant> = None;
    loop {
        spectra_rt::select! {
            c = ctl.recv() => {
                let Some(Ctl::Quit { handover }) = c else { continue };
                eprintln!("music: {}", if handover { "handing over to a new service" } else { "quit" });
                if !handover {
                    state_tx.send_modify(|s| s.bye = true);
                }
                quitting = Some(handover);
                if !slot.quit(handover) {
                    break;
                }
            }
            l = ended.recv() => {
                if quitting.is_some() {
                    linger = l.flatten();
                    break;
                }
            }
            () = spectra_rt::time::sleep(TICK) => {
                if let Some(new) = watch.tick((o.source)())
                    && let Some(c) = load(&new, &o.dir)
                {
                    let soft = run::soft_change(&cfg, &c);
                    src = new;
                    cfg = c;
                    if soft {
                        // 100 round 2: library rules, automatic sync: taken in
                        // place, no restart (no `hello`, no lists asked again).
                        bus.publish(Event::ConfigSoft(crate::hub::SoftConfig(Arc::new(cfg.clone()))));
                    } else {
                        generation += 1;
                        worker.abort();
                        worker = start(&cfg, generation);
                        eprintln!("music: config reloaded ({})", src.path().map_or("defaults".into(), |p| p.display().to_string()));
                    }
                }
                let alone = ctx.clients.load(Ordering::Relaxed) == 0 && !playable(&cfg) && !slot.running();
                match (alone, alone_since) {
                    (false, _) => alone_since = None,
                    (true, None) => alone_since = Some(Instant::now()),
                    (true, Some(t)) if t.elapsed() >= IDLE => {
                        eprintln!("music: nothing to play and no client; stopping");
                        break;
                    }
                    _ => {}
                }
            }
            () = &mut o.shutdown => {
                eprintln!("music: stopping");
                // Done: polled again while the player stops, it must wait
                // (a finished future panics, seen 2026-11-23 on SIGTERM).
                o.shutdown = Box::pin(std::future::pending());
                quitting = Some(false);
                if !slot.quit(false) {
                    break;
                }
            }
        }
    }
    worker.abort();
    // The last lines (`bye`) go out before the connections close.
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    server.abort();
    state_pump.abort();
    // Free for a new service; this mpv plays until it has taken over.
    release.release();
    if let Some(l) = linger {
        l.wait().await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[spectra_rt::test]
    async fn a_take_over_claims_a_free_socket_only_in_turn() {
        let t = tempfile::tempdir().unwrap();
        let s = t.path().join("s.sock");
        let turn = takeover::Turn::wait(&s).await.unwrap();
        let other = {
            let s = s.clone();
            spectra_rt::spawn(async move { claim(&s, true, Some(1)).await.unwrap().is_some() })
        };
        spectra_rt::time::sleep(Duration::from_millis(300)).await;
        assert!(!s.exists(), "taken past the one whose turn it is");
        drop(turn);
        assert!(other.await.unwrap());
    }
}
