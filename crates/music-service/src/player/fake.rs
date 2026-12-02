//! `FakePlayer`: the test double of `Player`.

use spectra_rt::sync::mpsc::{self, UnboundedSender};

use super::{Player, PlayerCmd, PlayerEvent, Setup};

/// Records commands; tests send events themselves.
#[derive(Clone, Default)]
pub struct FakePlayer {
    pub cmds: std::sync::Arc<std::sync::Mutex<Vec<PlayerCmd>>>,
    /// Each start's setup.
    pub started: std::sync::Arc<std::sync::Mutex<Vec<Setup>>>,
    pub events: std::sync::Arc<std::sync::Mutex<Option<UnboundedSender<PlayerEvent>>>>,
}

impl FakePlayer {
    pub fn take(&self) -> Vec<PlayerCmd> {
        std::mem::take(&mut *self.cmds.lock().unwrap())
    }

    pub fn send(&self, e: PlayerEvent) {
        if let Some(tx) = &*self.events.lock().unwrap() {
            let _ = tx.send(e);
        }
    }
}

impl Player for FakePlayer {
    fn start(
        &self,
        setup: Setup,
        events: UnboundedSender<PlayerEvent>,
    ) -> UnboundedSender<PlayerCmd> {
        self.started.lock().unwrap().push(setup);
        let _ = events.send(PlayerEvent::Ready);
        *self.events.lock().unwrap() = Some(events);
        let (tx, mut rx) = mpsc::unbounded_channel();
        let cmds = self.cmds.clone();
        spectra_rt::spawn(async move {
            while let Some(c) = rx.recv().await {
                cmds.lock().unwrap().push(c);
            }
        });
        tx
    }
}
