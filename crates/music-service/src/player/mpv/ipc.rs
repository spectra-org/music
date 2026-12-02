//! The JSON IPC session with mpv: commands encoded as lines, lines decoded
//! to events, mpv's request ids paired with the module's tokens.

use std::collections::HashMap;

use serde_json::{Value, json};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::UnixStream;
use spectra_rt::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::Exit;
use crate::player::{Media, PlayerCmd, PlayerEvent, PlayerFail};

/// Pairs mpv's ids with the module's tokens.
#[derive(Default)]
pub(super) struct Ids {
    next_req: u64,
    /// loadfile request id -> token
    pub(super) loads: HashMap<u64, u64>,
    /// playlist entry id -> token
    entries: HashMap<i64, u64>,
    /// A start-file seen before its loadfile reply.
    early_start: Option<i64>,
    /// A Load is on its way: an idle-active from before it (the one
    /// observe_property reports at once) must not end it.
    loading: bool,
    /// The token of the next track waiting in mpv's playlist: a `SetNext`
    /// for it again leaves it there, so its prefetch goes on (gapless). The
    /// token, not the url: every url carries a fresh salt.
    queued: Option<u64>,
}

impl Ids {
    /// A track failed: when it was the queued one, it is not queued any more.
    fn failed(&mut self, token: u64) -> Vec<PlayerEvent> {
        if self.queued == Some(token) {
            self.queued = None;
        }
        vec![PlayerEvent::Failed(token)]
    }

    /// A track started: the queued one is the current one now.
    fn started(&mut self, token: u64) -> Vec<PlayerEvent> {
        if self.queued == Some(token) {
            self.queued = None;
        }
        vec![PlayerEvent::Started(token)]
    }

    fn req(&mut self) -> u64 {
        self.next_req += 1;
        self.next_req
    }
}

fn line(v: Value) -> String {
    let mut s = v.to_string();
    s.push('\n');
    s
}

fn loadfile(ids: &mut Ids, m: &Media, mode: &str) -> String {
    let r = ids.req();
    ids.loads.insert(r, m.token);
    let opts = if m.start > 0.0 {
        format!("start={:.3}", m.start)
    } else {
        String::new()
    };
    line(json!({"command": ["loadfile", m.url, mode, -1, opts], "request_id": r}))
}

fn set(name: &str, v: Value) -> String {
    line(json!({"command": ["set_property", name, v]}))
}

/// Commands as IPC lines.
pub(super) fn encode(ids: &mut Ids, c: &PlayerCmd, volume: &mut u8) -> String {
    match c {
        PlayerCmd::Load {
            media,
            next,
            paused,
        } => {
            ids.loading = true;
            let mut s = set("pause", json!(paused));
            s.push_str(&loadfile(ids, media, "replace"));
            if let Some(n) = next {
                s.push_str(&loadfile(ids, n, "append"));
            }
            ids.queued = next.as_ref().map(|n| n.token);
            s
        }
        PlayerCmd::SetNext(n) => {
            let want = n.as_ref().map(|n| n.token);
            if want.is_some() && want == ids.queued {
                // Already queued: clearing it would throw its prefetch away.
                return String::new();
            }
            let mut s = line(json!({"command": ["playlist-clear"]}));
            if let Some(n) = n {
                s.push_str(&loadfile(ids, n, "append"));
            }
            ids.queued = want;
            s
        }
        PlayerCmd::Pause(p) => set("pause", json!(p)),
        PlayerCmd::Seek(t) => line(json!({"command": ["seek", t, "absolute"]})),
        PlayerCmd::Volume(v) => {
            *volume = *v;
            set("volume", json!(v))
        }
        PlayerCmd::Stop => {
            ids.queued = None;
            line(json!({"command": ["stop"]}))
        }
    }
}

/// One IPC line to events.
pub(super) fn decode(ids: &mut Ids, l: &str) -> Vec<PlayerEvent> {
    let Ok(v) = serde_json::from_str::<Value>(l) else {
        return Vec::new();
    };
    let entry = v.get("playlist_entry_id").and_then(Value::as_i64);
    if let Some(r) = v.get("request_id").and_then(Value::as_u64) {
        let Some(token) = ids.loads.remove(&r) else {
            return Vec::new();
        };
        if v.get("error").and_then(Value::as_str) != Some("success") {
            ids.loading = false;
            return ids.failed(token);
        }
        let Some(e) = v
            .get("data")
            .and_then(|d| d.get("playlist_entry_id"))
            .and_then(Value::as_i64)
        else {
            return Vec::new();
        };
        if ids.entries.len() > 1000 {
            ids.entries.clear();
        }
        ids.entries.insert(e, token);
        if ids.early_start == Some(e) {
            ids.early_start = None;
            return ids.started(token);
        }
        return Vec::new();
    }
    match v.get("event").and_then(Value::as_str) {
        Some("start-file") => {
            ids.loading = false;
            match entry.and_then(|e| ids.entries.get(&e)).copied() {
                Some(t) => ids.started(t),
                None => {
                    ids.early_start = entry;
                    Vec::new()
                }
            }
        }
        Some("playback-restart") => vec![PlayerEvent::Restarted],
        Some("end-file") if v.get("reason").and_then(Value::as_str) == Some("error") => {
            ids.loading = false;
            entry
                .and_then(|e| ids.entries.get(&e))
                .copied()
                .map(|t| ids.failed(t))
                .unwrap_or_default()
        }
        Some("property-change") => {
            let data = v.get("data");
            match v.get("name").and_then(Value::as_str) {
                Some("time-pos") => data
                    .and_then(Value::as_f64)
                    .map(|p| vec![PlayerEvent::Position(p)])
                    .unwrap_or_default(),
                Some("duration") => data
                    .and_then(Value::as_f64)
                    .map(|p| vec![PlayerEvent::Duration(p)])
                    .unwrap_or_default(),
                Some("pause") => data
                    .and_then(Value::as_bool)
                    .map(|p| vec![PlayerEvent::Paused(p)])
                    .unwrap_or_default(),
                Some("idle-active")
                    if data.and_then(Value::as_bool) == Some(true) && !ids.loading =>
                {
                    vec![PlayerEvent::Idle]
                }
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

pub(super) async fn session(
    r: UnixStream,
    mut w: UnixStream,
    headers: &[String],
    volume: &mut u8,
    rx: &mut UnboundedReceiver<PlayerCmd>,
    events: &UnboundedSender<PlayerEvent>,
) -> Exit {
    let mut ids = Ids::default();
    // Headers over IPC, not the command line (other users can read that).
    let mut init = set("http-header-fields", json!(headers));
    init.push_str(&set("volume", json!(*volume)));
    for (i, p) in ["time-pos", "pause", "duration", "idle-active"]
        .iter()
        .enumerate()
    {
        init.push_str(&line(json!({"command": ["observe_property", i + 1, p]})));
    }
    if w.write_all(init.as_bytes()).await.is_err() {
        return Exit::Died(PlayerFail::Crashed);
    }
    let _ = events.send(PlayerEvent::Ready);
    let mut lines = BufReader::new(r).lines();
    loop {
        spectra_rt::select! {
            c = rx.recv() => match c {
                None => {
                    let _ = w.write_all(&line(json!({"command": ["quit"]})).into_bytes()).await;
                    return Exit::Closed;
                }
                Some(c) => {
                    let s = encode(&mut ids, &c, volume);
                    if w.write_all(s.as_bytes()).await.is_err() {
                        return Exit::Died(PlayerFail::Crashed);
                    }
                }
            },
            l = lines.next_line() => match l {
                Ok(Some(l)) => {
                    for e in decode(&mut ids, &l) {
                        let _ = events.send(e);
                    }
                }
                _ => return Exit::Died(PlayerFail::Crashed),
            },
        }
    }
}
