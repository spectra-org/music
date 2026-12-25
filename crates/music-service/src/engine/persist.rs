//! Persistence: `music/player.json` (settings, queue, position), saved on
//! change, every `SAVE_EVERY_MS` while playing, and at quit or drop.

use super::*;
use spectra_music_core::provider::ids;

/// Kept across restarts in `music/player.json`: the settings, and
/// the queue in play order, where it was, whether it played, and when;
/// `handover`: saved for a new player taking over at once.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: String,
    pub queue: Vec<WireTrack>,
    pub index: usize,
    pub position: f64,
    pub playing: bool,
    pub saved_at: u64,
    /// A book or an episode was paused then (unix ms): smart rewind
    /// after a restart.
    pub paused_at: Option<u64>,
    pub handover: bool,
    /// Autoplay: the toggle, the config value it last followed, the
    /// played track ids (oldest first) and skip counts.
    pub autoplay: Option<bool>,
    pub autoplay_cfg: Option<bool>,
    pub played: Vec<String>,
    pub skips: HashMap<String, u8>,
    /// Queues of another kind kept aside.
    pub stash: kinds::switch::Stash,
    /// 1: ids are scoped by account; 0 (missing): from before.
    pub ids: u32,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            volume: 100,
            shuffle: false,
            repeat: "off".into(),
            queue: Vec::new(),
            index: 0,
            position: 0.0,
            playing: false,
            saved_at: 0,
            paused_at: None,
            handover: false,
            autoplay: None,
            autoplay_cfg: None,
            played: Vec::new(),
            skips: HashMap::new(),
            stash: Default::default(),
            ids: 0,
        }
    }
}

impl Engine {
    pub(super) fn maybe_save(&mut self) {
        if self.closed {
            return;
        }
        let key = (self.queue.rev(), self.queue.index(), self.is_playing());
        let now = self.now();
        if key != self.saved || (key.2 && now.saturating_sub(self.saved_ms) >= SAVE_EVERY_MS) {
            self.save();
        }
    }

    pub(super) fn save(&mut self) {
        let playing = self.is_playing();
        self.write(playing, false);
    }

    /// The last save: `handover` keeps playing for the next player; a plain
    /// quit comes back paused.
    pub(super) fn save_final(&mut self, handover: bool) {
        // A player still taking over carries the other's playing on: handed
        // over again (a switch asks more than once), it stays playing.
        let playing = handover && (self.is_playing() || self.preload.is_some() || self.carry_on);
        self.write(playing, handover);
        self.closed = true;
    }

    pub(super) fn write(&mut self, playing: bool, handover: bool) {
        self.saved = (self.queue.rev(), self.queue.index(), self.is_playing());
        self.saved_ms = self.now();
        let s = Saved {
            volume: self.volume,
            shuffle: self.queue.shuffle(),
            repeat: self.queue.repeat.as_str().into(),
            queue: self
                .queue
                .entries()
                .iter()
                .map(|e| WireTrack::of(&e.track))
                .collect(),
            index: self.queue.index(),
            position: match (self.preload, self.resume) {
                // Still taking over: where the other one plays now.
                (Some((p, at)), _) => handover::position(p, at, self.saved_ms),
                (None, Some((_, at))) if !self.loaded => at,
                _ => self.position_now(),
            },
            playing,
            saved_at: self.saved_ms,
            paused_at: self.spoken.paused_at,
            handover,
            autoplay: Some(self.auto.on),
            autoplay_cfg: self.auto.cfg,
            played: self.auto.played.iter().cloned().collect(),
            skips: self.auto.skips.clone(),
            stash: self.stash.clone(),
            ids: IDS,
        };
        if let Ok(t) = serde_json::to_string(&s) {
            let _ = std::fs::create_dir_all(&self.dir);
            let _ = spectra_servicekit::fsutil::write_atomic(&self.dir.join("player.json"), &t);
        }
    }
}

/// Saved, unless quit or shutdown saved already. A crash (kill -9) runs
/// nothing: the last periodic save stands.
impl Drop for Engine {
    fn drop(&mut self) {
        if !self.closed {
            self.save();
        }
    }
}

/// What `ids` says now (scoped).
pub const IDS: u32 = 1;

/// Reads `player.json` (defaults when missing or unreadable); one with
/// unscoped ids (an older service may write it at a handover) gets them
/// scoped by the default account (`migrate`).
pub fn load_saved(dir: &Path) -> Saved {
    let mut s = load_raw(dir).unwrap_or_default();
    if s.ids < IDS
        && let Some(a) = crate::migrate::default_account(dir)
    {
        scope_saved(&mut s, &a);
    }
    s
}

/// `player.json` as it is.
pub fn load_raw(dir: &Path) -> Option<Saved> {
    std::fs::read_to_string(dir.join("player.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

/// Unscoped ids scoped by `account` (queue, played, skips, kept
/// queues); true when it changed anything. Scoped ones stay.
pub fn scope_saved(s: &mut Saved, account: &str) -> bool {
    if s.ids >= IDS {
        return false;
    }
    let sc = |id: &mut String| {
        if ids::split(id).is_none() {
            *id = ids::scope(account, id);
        }
    };
    let sc_opt = |id: &mut Option<String>| {
        if let Some(i) = id {
            sc(i);
        }
    };
    let track = |w: &mut WireTrack| {
        sc(&mut w.track.id);
        sc_opt(&mut w.track.artist_id);
        sc_opt(&mut w.track.album_id);
        sc_opt(&mut w.cover);
        if w.track.account.is_empty() {
            w.track.account = account.to_string();
        }
    };
    s.queue.iter_mut().for_each(track);
    for k in s.stash.0.values_mut() {
        k.queue.iter_mut().for_each(track);
    }
    s.played.iter_mut().for_each(sc);
    s.skips = std::mem::take(&mut s.skips)
        .into_iter()
        .map(|(mut k, v)| {
            sc(&mut k);
            (k, v)
        })
        .collect();
    s.ids = IDS;
    true
}
