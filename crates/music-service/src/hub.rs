//! The service's own bus (083): what the library side (`run`) hears and
//! says. The socket server (`service`) turns client lines into requests and
//! the replies back into lines; a host shell's privacy state comes in as
//! `Sharing`. Broadcast, capacity 256 (as Spectra's bus).

use std::sync::Arc;

use spectra_music_core::model::{MusicCover, MusicInfo, MusicReply, MusicRequest};
use spectra_rt::sync::broadcast;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A host (Spectra) says a screen is shared: `[modes] sharing` applies.
    Sharing(bool),
    /// A client asks; `id` pairs the reply.
    MusicRequest {
        id: u64,
        request: Arc<MusicRequest>,
    },
    MusicInfoChanged(Arc<MusicInfo>),
    MusicReply {
        id: u64,
        reply: Arc<MusicReply>,
    },
    /// A cover is cached now: to every client.
    MusicCover(Arc<MusicCover>),
    /// MPRIS `Raise`: to every client.
    MusicRaise,
    /// The config changed only in what takes effect in place (100: library
    /// rules, automatic sync): no restart of the library side.
    ConfigSoft(SoftConfig),
}

/// A config for `Event::ConfigSoft` (compared by identity).
#[derive(Clone, Debug)]
pub struct SoftConfig(pub Arc<spectra_music_core::config::Config>);

impl PartialEq for SoftConfig {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

#[derive(Clone)]
pub struct Bus {
    tx: broadcast::Sender<Event>,
}

impl Bus {
    pub fn new() -> Bus {
        let (tx, _) = broadcast::channel(256);
        Bus { tx }
    }

    /// Publishing with no subscribers is not an error.
    pub fn publish(&self, event: Event) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}

impl Default for Bus {
    fn default() -> Self {
        Self::new()
    }
}
