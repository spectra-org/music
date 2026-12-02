//! Taking over (083) from whoever plays now, without stopping the music:
//! an older service on our socket (`spectra-music restart`, a rebuild the
//! daemon wants) or a `spectra player` from before 083 (075) on its own
//! socket. Both get `quit` with `handover`: they save with the handover
//! flag, give up socket, lock and MPRIS and keep their mpv playing until
//! ours has loaded the track where they are (080), then stop.

use std::path::Path;
use std::time::Duration;

use spectra_music_core::protocol::{self, ClientMsg};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::UnixStream;

use crate::link::{self, ToPlayer};

/// How long a handing-over peer gets to close its socket.
const GONE_WAIT: Duration = Duration::from_secs(5);

/// Sends `lines` and waits until the peer closes the connection. False:
/// nothing answered on `sock`.
async fn ask_to_go(sock: &Path, lines: &[String]) -> std::io::Result<bool> {
    let Ok(mut s) = UnixStream::connect(sock).await else {
        return Ok(false);
    };
    for l in lines {
        s.write_all(l.as_bytes()).await?;
    }
    let mut r = BufReader::new(s).lines();
    let gone = spectra_rt::time::timeout(GONE_WAIT, async {
        while let Ok(Some(_)) = r.next_line().await {}
    })
    .await;
    if gone.is_err() {
        eprintln!("music: {} did not close within 5 s", sock.display());
    }
    Ok(true)
}

/// A `spectra player` (075) on `sock`: hands over. True when one was there.
pub async fn legacy_player(sock: &Path) -> bool {
    let lines = [
        link::line(&ToPlayer::Hello { v: link::VERSION }),
        link::line(&ToPlayer::Quit { handover: true }),
    ];
    match ask_to_go(sock, &lines).await {
        Ok(true) => {
            eprintln!("music: took over from the old player process (075)");
            true
        }
        _ => false,
    }
}

/// One take-over at a time (108 addendum): an exclusive `flock` on
/// `<socket>.takeover`, held until dropped (after the socket is ours).
pub struct Turn(#[allow(dead_code)] std::fs::File);

/// How long a take-over waits for one before it.
const TURN_WAIT: Duration = Duration::from_secs(20);

impl Turn {
    pub async fn wait(sock: &Path) -> std::io::Result<Turn> {
        use rustix::fs::{FlockOperation, flock};
        let mut p = sock.as_os_str().to_owned();
        p.push(".takeover");
        let f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&p)?;
        let start = std::time::Instant::now();
        while flock(&f, FlockOperation::NonBlockingLockExclusive).is_err() {
            if start.elapsed() >= TURN_WAIT {
                eprintln!("music: another take-over still runs after 20 s; going on");
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(50)).await;
        }
        Ok(Turn(f))
    }
}

/// The pid of the service on `sock` now (its hello), if one answers.
pub async fn holder_pid(sock: &Path) -> Option<u32> {
    let s = UnixStream::connect(sock).await.ok()?;
    let mut r = BufReader::new(s).lines();
    let first = spectra_rt::time::timeout(Duration::from_secs(2), r.next_line())
        .await
        .ok()?
        .ok()??;
    match serde_json::from_str::<protocol::ServerMsg>(&first).ok()? {
        protocol::ServerMsg::Hello { pid, .. } => Some(pid),
        _ => None,
    }
}

/// An older service on `sock`: hands over. True when one was there.
pub async fn older_service(sock: &Path) -> bool {
    let lines = [
        protocol::line(&ClientMsg::Hello {
            client: "takeover".into(),
        }),
        protocol::line(&ClientMsg::Quit { handover: true }),
    ];
    matches!(ask_to_go(sock, &lines).await, Ok(true))
}
