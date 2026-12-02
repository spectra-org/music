//! The service's clients (083): the music app, the Spectra daemon and shell,
//! the CLI. Each connection gets `hello` and the state, then every state
//! change, cover and raise; its requests go onto the bus with an id and the
//! reply comes back to it alone (75 s at most, else a failure reply, as the
//! daemon did). A new library side (config reload) says `hello` again, so
//! clients ask for their lists anew.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use spectra_music_core::model::{MusicDone, MusicInfo, MusicReply, MusicRequest, MusicResult};
use spectra_music_core::protocol::{ClientMsg, ServerMsg, line};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::{UnixListener, UnixStream};
use spectra_rt::sync::broadcast::error::RecvError;
use spectra_rt::sync::mpsc::{self, UnboundedSender};
use spectra_rt::sync::watch;

use crate::hub::{Bus, Event};

/// How long a request may take: a password, a few requests (30 s each).
const WAIT: Duration = Duration::from_secs(75);

/// What every client sees: the state and which library side it is from.
#[derive(Clone, Default)]
pub struct Shared {
    pub generation: u64,
    pub info: Option<Arc<MusicInfo>>,
    /// The service stops on request: clients get `bye`.
    pub bye: bool,
}

/// What clients ask of the service itself.
#[derive(Debug, PartialEq)]
pub enum Ctl {
    Quit { handover: bool },
}

pub struct Ctx {
    pub bus: Bus,
    pub state: watch::Receiver<Shared>,
    pub ctl: UnboundedSender<Ctl>,
    /// The last host's privacy state (kept for new library sides).
    pub sharing: Arc<AtomicBool>,
    pub hello: String,
    /// Connected clients now.
    pub clients: AtomicUsize,
}

/// Accepts clients until the task is aborted, which closes every
/// connection too (a service handing over must let go of them).
pub async fn serve(listener: UnixListener, ctx: Arc<Ctx>) {
    let mut conns = spectra_rt::JoinSet::new();
    loop {
        spectra_rt::select! {
            a = listener.accept() => match a {
                Ok((s, _)) => conns.spawn(client(s, ctx.clone())),
                Err(_) => spectra_rt::time::sleep(Duration::from_millis(100)).await,
            },
            Some(_) = conns.join_next() => {}
        }
    }
}

/// Aborts the task when dropped (a cancelled client takes its reader along).
struct Owned(spectra_rt::JoinHandle<()>);

impl Drop for Owned {
    fn drop(&mut self) {
        self.0.abort();
    }
}

static IDS: AtomicU64 = AtomicU64::new(1);

fn unanswered(r: &MusicRequest) -> Option<ServerMsg> {
    match r {
        MusicRequest::List(l) => Some(ServerMsg::MusicResult(Box::new(MusicResult {
            req: l.req.clone(),
            kind: l.kind.clone(),
            error: Some("server".into()),
            ..Default::default()
        }))),
        MusicRequest::Action(a) => a.req.as_ref().map(|req| {
            ServerMsg::MusicDone(MusicDone {
                req: req.clone(),
                ok: false,
                error: Some("server".into()),
            })
        }),
    }
}

/// Puts a request on the bus; its answer goes to `tx` later, so the
/// client's other messages go on. An action without `req` gets none.
fn ask(bus: &Bus, tx: &UnboundedSender<ServerMsg>, request: MusicRequest) {
    let id = IDS.fetch_add(1, Ordering::Relaxed);
    let answered = match &request {
        MusicRequest::List(_) => true,
        MusicRequest::Action(a) => a.req.is_some(),
    };
    let request = Arc::new(request);
    if !answered {
        bus.publish(Event::MusicRequest { id, request });
        return;
    }
    let (bus, tx) = (bus.clone(), tx.clone());
    let mut rx = bus.subscribe();
    spectra_rt::spawn(async move {
        bus.publish(Event::MusicRequest {
            id,
            request: request.clone(),
        });
        let wait = async {
            loop {
                match rx.recv().await {
                    Ok(Event::MusicReply { id: got, reply }) if got == id => return Some(reply),
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return None,
                }
            }
        };
        let msg = match spectra_rt::time::timeout(WAIT, wait).await {
            Ok(Some(r)) => Some(match (*r).clone() {
                MusicReply::Result(r) => ServerMsg::MusicResult(Box::new(r)),
                MusicReply::Done(d) => ServerMsg::MusicDone(d),
            }),
            _ => unanswered(&request),
        };
        if let Some(m) = msg {
            let _ = tx.send(m);
        }
    });
}

fn on_line(ctx: &Ctx, tx: &UnboundedSender<ServerMsg>, l: &str) {
    match serde_json::from_str::<ClientMsg>(l) {
        Ok(ClientMsg::Hello { .. }) => {}
        Ok(ClientMsg::MusicList(r)) => ask(&ctx.bus, tx, MusicRequest::List(r)),
        Ok(ClientMsg::Music(a)) => ask(&ctx.bus, tx, MusicRequest::Action(a)),
        Ok(ClientMsg::Host { sharing }) => {
            ctx.sharing.store(sharing, Ordering::Relaxed);
            ctx.bus.publish(Event::Sharing(sharing));
        }
        Ok(ClientMsg::Quit { handover }) => {
            let _ = ctx.ctl.send(Ctl::Quit { handover });
        }
        // Another version's message: skipped.
        Err(_) => {}
    }
}

fn state_line(s: &Shared) -> Option<String> {
    s.info.as_ref().map(|i| {
        line(&ServerMsg::State {
            music: Box::new((**i).clone()),
        })
    })
}

async fn client(stream: UnixStream, ctx: Arc<Ctx>) {
    // Quit already: closed at once, without `hello` or `bye` (a `bye` is
    // only for those there when it was quit; a client coming late still
    // starts a new service, 2026-11-22).
    if ctx.state.borrow().bye {
        return;
    }
    ctx.clients.fetch_add(1, Ordering::Relaxed);
    talk(stream, &ctx).await;
    ctx.clients.fetch_sub(1, Ordering::Relaxed);
}

async fn talk(stream: UnixStream, ctx: &Arc<Ctx>) {
    let mut state = ctx.state.clone();
    let mut push = ctx.bus.subscribe();
    let (tx, mut replies) = mpsc::unbounded_channel::<ServerMsg>();
    let (r, mut w) = (stream.clone(), stream);
    let _reader = {
        let ctx = ctx.clone();
        Owned(spectra_rt::spawn(async move {
            let mut lines = BufReader::new(r).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                if !l.trim().is_empty() {
                    on_line(&ctx, &tx, &l);
                }
            }
        }))
    };
    let (mut generation, first) = {
        let s = state.borrow_and_update();
        (s.generation, state_line(&s))
    };
    let mut out = ctx.hello.clone();
    out.push_str(&first.unwrap_or_default());
    if w.write_all(out.as_bytes()).await.is_err() {
        return;
    }
    loop {
        let out = spectra_rt::select! {
            c = state.changed() => {
                if c.is_err() { break; }
                let s = state.borrow_and_update().clone();
                if s.bye {
                    let _ = w.write_all(line(&ServerMsg::Bye).as_bytes()).await;
                    break;
                }
                let st = state_line(&s).unwrap_or_default();
                if s.generation != generation {
                    generation = s.generation;
                    format!("{}{st}", ctx.hello)
                } else {
                    st
                }
            }
            e = push.recv() => match e {
                Ok(Event::MusicCover(c)) => line(&ServerMsg::MusicCover((*c).clone())),
                Ok(Event::MusicRaise) => line(&ServerMsg::MusicRaise),
                Ok(_) | Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            },
            m = replies.recv() => match m {
                Some(m) => line(&m),
                None => break,
            },
        };
        if out.is_empty() {
            continue;
        }
        if w.write_all(out.as_bytes()).await.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A client coming after `quit` (a new daemon right after it,
    /// 2026-11-22) is closed at once, never told `bye`.
    #[spectra_rt::test]
    async fn a_late_client_gets_no_bye() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("m.sock");
        let (state_tx, state) = watch::channel(Shared::default());
        let (ctl, _ctl_rx) = mpsc::unbounded_channel();
        let ctx = Arc::new(Ctx {
            bus: Bus::new(),
            state,
            ctl,
            sharing: Default::default(),
            hello: "{\"type\":\"hello\"}\n".into(),
            clients: Default::default(),
        });
        state_tx.send_modify(|s| s.bye = true);
        let server = spectra_rt::spawn(serve(UnixListener::bind(&p).unwrap(), ctx));
        let s = UnixStream::connect(&p).await.unwrap();
        let mut lines = BufReader::new(s).lines();
        let first = spectra_rt::time::timeout(Duration::from_secs(5), lines.next_line())
            .await
            .expect("closed at once");
        assert!(matches!(first, Ok(None)), "{first:?}");
        server.abort();
    }
}
