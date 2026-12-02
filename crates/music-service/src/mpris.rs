//! The own player on MPRIS: `org.mpris.MediaPlayer2.spectra`, so the
//! media widget and panel, media keys and the OSD control it like any
//! player. Calls go to the module as `Cmd`s; the module pushes a `View`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use spectra_rt::sync::mpsc::UnboundedSender;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::{ObjectPath, OwnedVariant as OwnedValue, Variant as Value};

mod export;
mod root;
pub use export::Mpris;

pub const NAME: &str = "org.mpris.MediaPlayer2.spectra";
pub const PATH: &str = "/org/mpris/MediaPlayer2";
const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

/// What a client asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Raise,
    PlayPause,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    /// Microseconds, relative.
    Seek(i64),
    /// Track id (object path) and microseconds.
    SetPosition(String, i64),
    /// 0.0-1.0.
    Volume(f64),
    Shuffle(bool),
    /// `None`, `Track` or `Playlist`.
    Loop(String),
}

/// The current track's metadata. With the privacy on, only the id and
/// length are set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    /// The entry's uid in the queue.
    pub uid: Option<u64>,
    pub length_us: i64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub art_url: Option<String>,
    pub track_number: Option<u32>,
}

pub fn track_path(uid: u64) -> String {
    format!("/org/mpris/MediaPlayer2/spectra/track/{uid}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// `Playing`, `Paused` or `Stopped`.
    pub status: &'static str,
    pub loop_status: &'static str,
    pub shuffle: bool,
    pub volume: f64,
    pub position_us: i64,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_play: bool,
    pub meta: Meta,
}

impl Default for View {
    fn default() -> Self {
        Self {
            status: "Stopped",
            loop_status: "None",
            shuffle: false,
            volume: 1.0,
            position_us: 0,
            can_next: false,
            can_prev: false,
            can_play: false,
            meta: Meta::default(),
        }
    }
}

struct Shared {
    view: View,
    /// When `view.position_us` was true.
    at: Instant,
}

impl Shared {
    fn position(&self) -> i64 {
        let mut p = self.view.position_us;
        if self.view.status == "Playing" {
            p += self.at.elapsed().as_micros() as i64;
        }
        if self.view.meta.length_us > 0 {
            p = p.min(self.view.meta.length_us);
        }
        p.max(0)
    }
}

struct PlayerIface {
    tx: UnboundedSender<Cmd>,
    shared: Arc<Mutex<Shared>>,
}

impl PlayerIface {
    fn view(&self) -> View {
        self.shared.lock().unwrap().view.clone()
    }

    fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
}

fn owned(v: Value<'_>) -> OwnedValue {
    OwnedValue::try_from(v).expect("no file descriptors")
}

fn metadata(m: &Meta) -> HashMap<String, OwnedValue> {
    let mut out = HashMap::new();
    let path = m.uid.map_or(NO_TRACK.to_string(), track_path);
    if let Ok(p) = ObjectPath::try_from(path) {
        out.insert("mpris:trackid".into(), owned(Value::from(p)));
    }
    if m.uid.is_none() {
        return out;
    }
    if m.length_us > 0 {
        out.insert("mpris:length".into(), owned(Value::from(m.length_us)));
    }
    if let Some(t) = &m.title {
        out.insert("xesam:title".into(), owned(Value::from(t.clone())));
    }
    if let Some(a) = &m.artist {
        out.insert("xesam:artist".into(), owned(Value::from(vec![a.clone()])));
    }
    if let Some(a) = &m.album {
        out.insert("xesam:album".into(), owned(Value::from(a.clone())));
    }
    if let Some(u) = &m.art_url {
        out.insert("mpris:artUrl".into(), owned(Value::from(u.clone())));
    }
    if let Some(n) = m.track_number {
        out.insert("xesam:trackNumber".into(), owned(Value::from(n as i32)));
    }
    out
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl PlayerIface {
    fn next(&self) {
        self.send(Cmd::Next);
    }

    fn previous(&self) {
        self.send(Cmd::Previous);
    }

    fn pause(&self) {
        self.send(Cmd::Pause);
    }

    fn play_pause(&self) {
        self.send(Cmd::PlayPause);
    }

    fn stop(&self) {
        self.send(Cmd::Stop);
    }

    fn play(&self) {
        self.send(Cmd::Play);
    }

    fn seek(&self, offset: i64) {
        self.send(Cmd::Seek(offset));
    }

    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
        self.send(Cmd::SetPosition(track_id.to_string(), position));
    }

    fn open_uri(&self, _uri: &str) {}

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> String {
        self.view().status.into()
    }

    #[zbus(property)]
    fn loop_status(&self) -> String {
        self.view().loop_status.into()
    }

    #[zbus(property)]
    fn set_loop_status(&mut self, v: String) {
        self.send(Cmd::Loop(v));
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn set_rate(&mut self, _v: f64) {}

    #[zbus(property)]
    fn shuffle(&self) -> bool {
        self.view().shuffle
    }

    #[zbus(property)]
    fn set_shuffle(&mut self, v: bool) {
        self.send(Cmd::Shuffle(v));
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        metadata(&self.view().meta)
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.view().volume
    }

    #[zbus(property)]
    fn set_volume(&mut self, v: f64) {
        self.send(Cmd::Volume(v));
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        self.shared.lock().unwrap().position()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn minimum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn maximum_rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.view().can_next
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.view().can_prev
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.view().can_play
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.view().can_play
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.view().meta.uid.is_some()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}
