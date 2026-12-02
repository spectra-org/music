//! The exported player: both interfaces on a connection (or the session
//! bus with the well-known name); `update` signals what changed.

use super::root::Root;
use super::*;

/// The exported player; `update` pushes a new view and signals changes.
pub struct Mpris {
    conn: zbus::Connection,
    shared: Arc<Mutex<Shared>>,
    last: View,
}

impl Mpris {
    /// Exports both interfaces on `conn` (a well-known name is the
    /// caller's: `claim` on the session bus, none on a p2p connection).
    pub async fn serve(conn: zbus::Connection, tx: UnboundedSender<Cmd>) -> zbus::Result<Self> {
        let shared = Arc::new(Mutex::new(Shared {
            view: View::default(),
            at: Instant::now(),
        }));
        conn.object_server()
            .at(PATH, Root { tx: tx.clone() })
            .await?;
        conn.object_server()
            .at(
                PATH,
                PlayerIface {
                    tx,
                    shared: shared.clone(),
                },
            )
            .await?;
        Ok(Self {
            conn,
            shared,
            last: View::default(),
        })
    }

    /// The session bus with the well-known name; `None` (logged) when
    /// there is no bus or another process has the name.
    pub async fn session(tx: UnboundedSender<Cmd>) -> Option<Self> {
        let conn = match zbus::Connection::session().await {
            Ok(c) => c,
            Err(_) => {
                eprintln!("music: no session bus; no MPRIS");
                return None;
            }
        };
        let m = match Self::serve(conn.clone(), tx).await {
            Ok(m) => m,
            Err(_) => {
                eprintln!("music: MPRIS export failed");
                return None;
            }
        };
        if conn.request_name(NAME).await.is_err() {
            eprintln!("music: {NAME} is taken; no MPRIS");
            return None;
        }
        Some(m)
    }

    /// `view.position_us` is the position now; only changes other than the
    /// position are signalled (Position has no change signal).
    pub async fn update(&mut self, view: View) {
        {
            let mut s = self.shared.lock().unwrap();
            s.view = view.clone();
            s.at = Instant::now();
        }
        let still = View {
            position_us: 0,
            ..view.clone()
        };
        if still
            == (View {
                position_us: 0,
                ..self.last.clone()
            })
        {
            return;
        }
        let Ok(iface) = self
            .conn
            .object_server()
            .interface::<_, PlayerIface>(PATH)
            .await
        else {
            return;
        };
        let (old, new) = (&self.last, &view);
        let i = iface.get().await;
        let e = iface.signal_emitter();
        if old.status != new.status {
            let _ = i.playback_status_changed(e).await;
        }
        if old.loop_status != new.loop_status {
            let _ = i.loop_status_changed(e).await;
        }
        if old.shuffle != new.shuffle {
            let _ = i.shuffle_changed(e).await;
        }
        if old.volume != new.volume {
            let _ = i.volume_changed(e).await;
        }
        if old.meta != new.meta {
            let _ = i.metadata_changed(e).await;
            let _ = i.can_seek_changed(e).await;
        }
        if old.can_next != new.can_next {
            let _ = i.can_go_next_changed(e).await;
        }
        if old.can_prev != new.can_prev {
            let _ = i.can_go_previous_changed(e).await;
        }
        if old.can_play != new.can_play {
            let _ = i.can_play_changed(e).await;
            let _ = i.can_pause_changed(e).await;
        }
        drop(i);
        self.last = view;
    }

    /// The `Seeked` signal (after a seek or a jump in position).
    pub async fn seeked(&self, position_us: i64) {
        if let Ok(iface) = self
            .conn
            .object_server()
            .interface::<_, PlayerIface>(PATH)
            .await
        {
            let _ = PlayerIface::seeked(iface.signal_emitter(), position_us).await;
        }
    }
}
