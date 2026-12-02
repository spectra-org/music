//! The player socket: claimed under a lock, served with every connection
//! carried by `link::pump`, given up file first.

use super::*;

pub use spectra_servicekit::socket::{Bound, Release, claim};

/// `run` on a claimed socket: every connection is carried by `link::pump`.
pub async fn serve(
    bound: Bound,
    deps: Deps,
    dir: PathBuf,
    shutdown: impl Future<Output = ()>,
) -> anyhow::Result<()> {
    let (tx, inbox) = mpsc::unbounded_channel::<In>();
    let mut tasks = JoinSet::new();
    let (listener, release) = bound.into_parts();
    tasks.spawn(async move {
        let mut n = 0u64;
        let mut conns = JoinSet::new();
        loop {
            spectra_rt::select! {
                a = listener.accept() => match a {
                    Ok((s, _)) => {
                        n += 1;
                        let (out_tx, out_rx) = mpsc::unbounded_channel::<FromPlayer>();
                        if tx.send(In::Open(n, out_tx)).is_err() {
                            return;
                        }
                        conns.spawn(carry(n, s, out_rx, tx.clone()));
                    }
                    Err(_) => spectra_rt::time::sleep(Duration::from_millis(100)).await,
                },
                Some(_) = conns.join_next() => {}
            }
        }
    });
    let r = run_engine(deps, dir, inbox, shutdown).await;
    // The last lines (a `bye`) go out before the connections close.
    spectra_rt::time::sleep(Duration::from_millis(100)).await;
    drop(tasks);
    // Gone before the lock is free: a new player never loses its file.
    release.release();
    // Free for the new player; this mpv plays until it has taken over.
    let linger = r?;
    if let Some(l) = linger {
        l.wait().await;
    }
    Ok(())
}

async fn carry(n: u64, s: UnixStream, out: UnboundedReceiver<FromPlayer>, tx: UnboundedSender<In>) {
    let (in_tx, mut in_rx) = mpsc::unbounded_channel::<ToPlayer>();
    let forward = async {
        while let Some(m) = in_rx.recv().await {
            if tx.send(In::Line(n, Box::new(m))).is_err() {
                return;
            }
        }
    };
    spectra_rt::future::zip(link::pump(s, out, in_tx), forward).await;
    let _ = tx.send(In::Closed(n));
}
