//! Module tests: the shared harness (`H`, start helpers, the bus); the fakes
//! live in `fake_source`, `fake_net` and `host`, the tests in one file per area.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::hub::{Bus, Event};
use spectra_music_core::model::{
    MusicActionReq, MusicAlbum, MusicArtist, MusicEntry, MusicInfo, MusicItem, MusicListReq,
    MusicPlaylist, MusicReply, MusicRequest, MusicResult, MusicTrack,
};
use spectra_rt::BoxFuture;
use spectra_rt::sync::broadcast::Receiver;
use spectra_rt::sync::mpsc::{self, UnboundedSender};
use spectra_rt::time::timeout;
use spectra_secret::{FakeStore, SecretStore};

use crate::config::Config;
use crate::engine::{self, In, MprisMode};
use crate::http::{NetError, Request, Response, Transport};
use crate::link::{Conn, FromPlayer, PlayerHost, ToPlayer};
use crate::player::{FakePlayer, PlayerCmd, PlayerEvent, PlayerFail, Setup};
use crate::run::{Deps, run};
use crate::source::{
    Album, AlbumSort, Artist, Covered, Covers, Fixed, LyricsSource, MusicLibrary, Playlist,
    Provider, Res, Scrobbles, SearchResult, ServerInfo, Similar, SourceError, StarKind, Stars,
    Streams, Track,
};

const WAIT: Duration = Duration::from_secs(5);
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, b'j'];

pub(crate) mod fake_net;
mod fake_source;
mod host;

use fake_net::*;
use fake_source::*;
use host::*;

fn config(enable: bool) -> Config {
    let mut c: Config = toml::from_str(
        "[[accounts]]\nname = \"home\"\nurl = \"https://m.invalid\"\nusername = \"me\"\n",
    )
    .unwrap();
    c.enable = enable;
    // Autoplay only where a test turns it on: the others count entries.
    c.autoplay.enable = false;
    c
}

struct H {
    bus: Bus,
    rx: Receiver<Event>,
    src: Arc<FakeSource>,
    player: FakePlayer,
    clock: Arc<AtomicU64>,
    dir: tempfile::TempDir,
    host: Arc<TestHost>,
    task: spectra_rt::JoinHandle<anyhow::Result<()>>,
}

fn clock_of(clock: &Arc<AtomicU64>) -> crate::Clock {
    let clock = clock.clone();
    Arc::new(move || clock.load(Ordering::Relaxed))
}

fn engine_deps(
    src: Arc<FakeSource>,
    player: FakePlayer,
    clock: &Arc<AtomicU64>,
    mpris: MprisMode,
) -> engine::Deps {
    engine::Deps {
        transport: no_net(),
        player: Arc::new(player),
        mpris,
        clock: clock_of(clock),
        salt: Arc::new(|| "salt".into()),
        source: Some(Fixed::any(src)),
    }
}

fn deps(src: Arc<FakeSource>, clock: &Arc<AtomicU64>, host: Arc<dyn PlayerHost>) -> Deps {
    Deps {
        transport: no_net(),
        secrets: Arc::new(FakeStore::default()),
        host,
        clock: clock_of(clock),
        salt: Arc::new(|| "salt".into()),
        source: Some(Fixed::any(src)),
        lrclib: "https://lrclib.invalid".into(),
    }
}

/// Daemon deps with an in-memory player nobody looks at.
fn bare_deps(src: Arc<FakeSource>, dir: &std::path::Path) -> Deps {
    let clock = Arc::new(AtomicU64::new(0));
    let host = TestHost::new(
        engine_deps(src.clone(), FakePlayer::default(), &clock, MprisMode::Off),
        dir.join("music"),
    );
    deps(src, &clock, host)
}

fn start_with(cfg: Config, mpris: MprisMode) -> H {
    let src = Arc::new(FakeSource::lib());
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(AtomicU64::new(1_000_000));
    let player = FakePlayer::default();
    let host = TestHost::new(
        engine_deps(src.clone(), player.clone(), &clock, mpris),
        dir.path().join("music"),
    );
    start_at(cfg, src, dir, clock, player, host)
}

fn start_at(
    cfg: Config,
    src: Arc<FakeSource>,
    dir: tempfile::TempDir,
    clock: Arc<AtomicU64>,
    player: FakePlayer,
    host: Arc<TestHost>,
) -> H {
    let bus = Bus::new();
    let rx = bus.subscribe();
    let task = spectra_rt::spawn(run(
        bus.clone(),
        cfg,
        deps(src.clone(), &clock, host.clone()),
        dir.path().join("music"),
    ));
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

fn start(enable: bool) -> H {
    start_with(config(enable), MprisMode::Off)
}

static IDS: AtomicU64 = AtomicU64::new(1);

impl H {
    async fn info(&mut self, ok: impl Fn(&MusicInfo) -> bool) -> MusicInfo {
        timeout(WAIT, async {
            loop {
                if let Ok(Event::MusicInfoChanged(i)) = self.rx.recv().await
                    && ok(&i)
                {
                    return (*i).clone();
                }
            }
        })
        .await
        .expect("no such state")
    }

    async fn ask(&mut self, request: MusicRequest) -> MusicReply {
        let id = IDS.fetch_add(1, Ordering::Relaxed);
        self.bus.publish(Event::MusicRequest {
            id,
            request: Arc::new(request),
        });
        timeout(WAIT, async {
            loop {
                if let Ok(Event::MusicReply { id: got, reply }) = self.rx.recv().await
                    && got == id
                {
                    return (*reply).clone();
                }
            }
        })
        .await
        .expect("no reply")
    }

    async fn list(&mut self, kind: &str, id: Option<&str>) -> MusicResult {
        let r = self
            .ask(MusicRequest::List(MusicListReq {
                req: "r".into(),
                kind: kind.into(),
                id: id.map(Into::into),
                ..Default::default()
            }))
            .await;
        match r {
            MusicReply::Result(r) => r,
            other => panic!("{other:?}"),
        }
    }

    async fn act(&mut self, a: MusicActionReq) -> Result<(), String> {
        let a = MusicActionReq {
            req: Some("d".into()),
            ..a
        };
        match self.ask(MusicRequest::Action(a)).await {
            MusicReply::Done(d) if d.ok => Ok(()),
            MusicReply::Done(d) => Err(d.error.unwrap_or_default()),
            other => panic!("{other:?}"),
        }
    }

    async fn cmds(&self, n: usize) -> Vec<PlayerCmd> {
        let mut out = Vec::new();
        timeout(WAIT, async {
            while out.len() < n {
                out.extend(self.player.take());
                spectra_rt::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("got only {out:?}"));
        out
    }

    async fn ready(&mut self) {
        self.info(|i| i.status == "ok").await;
    }

    /// The library sync finished (ok).
    async fn synced(&mut self) -> MusicInfo {
        self.info(|i| i.library.status == "ok").await
    }

    /// Stops the daemon side (a config reload or daemon restart) and starts
    /// it again on the same state dir, server and player.
    async fn restart(self, cfg: Config) -> H {
        self.task.abort();
        let _ = self.task.await;
        start_at(cfg, self.src, self.dir, self.clock, self.player, self.host)
    }

    async fn wait_for(&self, what: &str, ok: impl Fn(&H) -> bool) {
        timeout(WAIT, async {
            while !ok(self) {
                spectra_rt::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("waited for {what}"));
    }

    fn cover_fetches(&self, id: &str) -> usize {
        self.src
            .covers
            .lock()
            .unwrap()
            .iter()
            .filter(|c| *c == id)
            .count()
    }
}

fn action(name: &str) -> MusicActionReq {
    MusicActionReq {
        action: name.into(),
        ..Default::default()
    }
}

fn first_album(r: &MusicResult) -> MusicAlbum {
    match &r.items[0] {
        MusicEntry::Item(MusicItem::Album(a)) => a.clone(),
        other => panic!("{other:?}"),
    }
}

mod accounts;
mod accounts_manager;
mod autoplay;
mod connect;
mod covers;
mod handover;
mod listening;
mod lists;
mod lyrics;
mod mpris_p2p;
mod play;
mod player_process;
mod privacy;
mod queue;
mod spoken;
mod spoken_groups;
mod spoken_resume;
mod store_only;
mod subsonic;
mod sync;
