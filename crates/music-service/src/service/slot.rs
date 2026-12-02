//! The player engine inside the service (083): what was the player process
//! (075) now runs as a task of the service. The library side reaches it
//! through `PlayerHost` as before; a connection is a pair of channels into
//! the engine's inbox instead of a socket. `spawn` starts the engine again
//! after it stopped (music off, then on); once the service quits it never
//! starts again.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use spectra_rt::BoxFuture;
use spectra_rt::sync::mpsc::{self, UnboundedSender};

use crate::engine::{self, In, Linger};
use crate::link::{Conn, FromPlayer, PlayerHost, ToPlayer};

pub struct Slot {
    deps: engine::Deps,
    dir: PathBuf,
    inbox: Mutex<Option<UnboundedSender<In>>>,
    next: AtomicU64,
    closing: AtomicBool,
    /// An engine ended (with the mpv that plays on after a handover).
    ended: UnboundedSender<Option<Linger>>,
}

impl Slot {
    pub fn new(deps: engine::Deps, dir: PathBuf, ended: UnboundedSender<Option<Linger>>) -> Self {
        Self {
            deps,
            dir,
            inbox: Mutex::new(None),
            next: AtomicU64::new(1),
            closing: AtomicBool::new(false),
            ended,
        }
    }

    fn live(&self) -> Option<UnboundedSender<In>> {
        let g = self.inbox.lock().unwrap();
        g.as_ref().filter(|t| !t.is_closed()).cloned()
    }

    pub fn running(&self) -> bool {
        self.live().is_some()
    }

    /// Starts the engine unless one runs (or the service is quitting).
    pub fn start(&self) {
        if self.closing.load(Ordering::Relaxed) {
            return;
        }
        let mut g = self.inbox.lock().unwrap();
        if g.as_ref().is_some_and(|t| !t.is_closed()) {
            return;
        }
        let (tx, inbox) = mpsc::unbounded_channel::<In>();
        *g = Some(tx);
        let (deps, dir, ended) = (self.deps.clone(), self.dir.clone(), self.ended.clone());
        spectra_rt::spawn(async move {
            let r = engine::run_engine(deps, dir, inbox, std::future::pending()).await;
            let linger = r.unwrap_or_else(|e| {
                eprintln!("music: player: {e:#}");
                None
            });
            let _ = ended.send(linger);
        });
    }

    /// A connection to the running engine.
    pub fn open(&self) -> std::io::Result<Conn> {
        let gone = || std::io::Error::from(std::io::ErrorKind::NotConnected);
        let inbox = self.live().ok_or_else(gone)?;
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let (out_tx, rx) = mpsc::unbounded_channel::<FromPlayer>();
        inbox.send(In::Open(n, out_tx)).map_err(|_| gone())?;
        let (tx, mut lines) = mpsc::unbounded_channel::<ToPlayer>();
        spectra_rt::spawn(async move {
            while let Some(m) = lines.recv().await {
                if inbox.send(In::Line(n, Box::new(m))).is_err() {
                    return;
                }
            }
            let _ = inbox.send(In::Closed(n));
        });
        Ok(Conn { tx, rx })
    }

    /// Asks the engine to save and stop (`handover`: its mpv plays on until
    /// a new service took over); none starts again. False when none ran.
    pub fn quit(&self, handover: bool) -> bool {
        self.closing.store(true, Ordering::Relaxed);
        match self.open() {
            Ok(c) => c.tx.send(ToPlayer::Quit { handover }).is_ok(),
            Err(_) => false,
        }
    }
}

/// The library side's view of the engine.
pub struct Host(pub Arc<Slot>);

impl PlayerHost for Host {
    fn connect(&self) -> BoxFuture<'_, std::io::Result<Conn>> {
        let r = self.0.open();
        Box::pin(async move { r })
    }

    fn spawn(&self) -> std::io::Result<()> {
        self.0.start();
        Ok(())
    }
}
