//! The player process in memory: a `PlayerHost` that runs the engine
//! as a task and connects to it over channels.

use super::*;

type Running = (
    UnboundedSender<In>,
    spectra_rt::JoinHandle<anyhow::Result<()>>,
);

/// The player process in memory: `spawn` runs the engine as a task,
/// `connect` reaches it over channels as the socket would.
pub(super) struct TestHost {
    deps: engine::Deps,
    dir: std::path::PathBuf,
    running: Mutex<Option<Running>>,
    spawns: AtomicU64,
    conns: AtomicU64,
}

impl TestHost {
    pub(super) fn new(deps: engine::Deps, dir: std::path::PathBuf) -> Arc<Self> {
        Arc::new(Self {
            deps,
            dir,
            running: Mutex::new(None),
            spawns: AtomicU64::new(0),
            conns: AtomicU64::new(0),
        })
    }

    /// A crash: gone without a word (its Drop still saves, as the
    /// periodic save would have).
    pub(super) fn kill(&self) {
        if let Some((_, h)) = self.running.lock().unwrap().take() {
            h.abort();
        }
    }

    pub(super) fn spawns(&self) -> u64 {
        self.spawns.load(Ordering::Relaxed)
    }

    pub(super) fn alive(&self) -> bool {
        self.running
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|(_, h)| !h.is_finished())
    }
}

impl PlayerHost for TestHost {
    fn connect(&self) -> BoxFuture<'_, std::io::Result<Conn>> {
        Box::pin(async move {
            let refused = || std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
            let inbox = match &*self.running.lock().unwrap() {
                Some((tx, h)) if !h.is_finished() => tx.clone(),
                _ => return Err(refused()),
            };
            let n = self.conns.fetch_add(1, Ordering::Relaxed);
            let (tx, mut to) = mpsc::unbounded_channel::<ToPlayer>();
            let (from, rx) = mpsc::unbounded_channel::<FromPlayer>();
            inbox.send(In::Open(n, from)).map_err(|_| refused())?;
            spectra_rt::spawn(async move {
                while let Some(m) = to.recv().await {
                    if inbox.send(In::Line(n, Box::new(m))).is_err() {
                        return;
                    }
                }
                let _ = inbox.send(In::Closed(n));
            });
            Ok(Conn { tx, rx })
        })
    }

    fn spawn(&self) -> std::io::Result<()> {
        let (tx, rx) = mpsc::unbounded_channel();
        let h = spectra_rt::spawn(engine::run(
            self.deps.clone(),
            self.dir.clone(),
            rx,
            std::future::pending(),
        ));
        *self.running.lock().unwrap() = Some((tx, h));
        self.spawns.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}
