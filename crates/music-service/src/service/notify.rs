//! Telling systemd that a taking-over service is now the unit's main
//! process (108): under the home-manager unit (107, `NotifyAccess=all`) a
//! hand-over runs from `ExecReload` (`spectra-music handover`), so the new
//! service is a child of the reload, not the unit's main process. Before the
//! old one is asked to go, the new one sends `MAINPID=<own pid>` to
//! `$NOTIFY_SOCKET`; systemd then keeps the unit running when the old one
//! exits (it reads notifications before it reaps children). Without
//! `NOTIFY_SOCKET` (spawned, `spectra-org/shell/tools/dev`): nothing.
//!
//! 108 addendum: systemd takes a `MAINPID` that is not its own child as
//! "alien" ("Supervising process … which is not our child") and never waits
//! for an alien main process on a stop: SIGTERM and SIGKILL in the same
//! instant (the music died without saving at every stop after a switch).
//! So the new service waits until `handover` (its parent) has exited and it
//! was reparented to the user manager (a subreaper, `$MANAGERPID`), then
//! sends `MAINPID`: systemd's own child, waited for like `ExecStart`'s.

use std::time::Duration;

/// How long the new service waits for its parent (`handover`) to go.
const ADOPT_WAIT: Duration = Duration::from_secs(5);

/// Under the unit (`NOTIFY_SOCKET`): once adopted by the manager, this
/// process becomes the unit's main process. Elsewhere: nothing.
pub async fn become_main() {
    if std::env::var_os("NOTIFY_SOCKET").is_none_or(|s| s.is_empty()) {
        return;
    }
    let manager = std::env::var("MANAGERPID")
        .ok()
        .and_then(|v| v.parse().ok());
    let first = std::os::unix::process::parent_id();
    let start = std::time::Instant::now();
    while !adopted(std::os::unix::process::parent_id(), manager, first) {
        if start.elapsed() >= ADOPT_WAIT {
            eprintln!("music: the manager did not adopt this process within 5 s; going on");
            break;
        }
        spectra_rt::time::sleep(Duration::from_millis(20)).await;
    }
    if main_pid() {
        spectra_rt::time::sleep(SETTLE).await;
    }
}

/// Whether `ppid` is the manager: `$MANAGERPID` when known (already true
/// for `ExecStart`'s process), else any parent but the first (`handover`).
fn adopted(ppid: u32, manager: Option<u32>, first: u32) -> bool {
    match manager {
        Some(m) => ppid == m,
        None => ppid != first,
    }
}

/// Sends `MAINPID=<this pid>` when systemd listens; true when sent.
pub fn main_pid() -> bool {
    let Some(sock) = std::env::var_os("NOTIFY_SOCKET").filter(|s| !s.is_empty()) else {
        return false;
    };
    let msg = format!("MAINPID={}\n", std::process::id());
    match send(&sock.to_string_lossy(), msg.as_bytes()) {
        Ok(()) => {
            eprintln!("music: told systemd this is the unit's main process now");
            true
        }
        Err(e) => {
            eprintln!("music: NOTIFY_SOCKET: {e}");
            false
        }
    }
}

/// One datagram to a notify socket: a path, or `@name` (abstract).
pub fn send(sock: &str, msg: &[u8]) -> std::io::Result<()> {
    use std::os::unix::net::{SocketAddr, UnixDatagram};
    let d = UnixDatagram::unbound()?;
    let addr = match sock.strip_prefix('@') {
        Some(name) => {
            use std::os::linux::net::SocketAddrExt;
            SocketAddr::from_abstract_name(name.as_bytes())?
        }
        None => SocketAddr::from_pathname(sock)?,
    };
    d.send_to_addr(msg, &addr)?;
    Ok(())
}

/// A moment for systemd to take the new main process in before the old one
/// is asked to go.
pub const SETTLE: Duration = Duration::from_millis(150);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_one_datagram_to_a_path() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("notify");
        let rx = std::os::unix::net::UnixDatagram::bind(&p).unwrap();
        send(p.to_str().unwrap(), b"MAINPID=7\n").unwrap();
        let mut buf = [0u8; 64];
        let n = rx.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"MAINPID=7\n");
        assert!(send(t.path().join("none").to_str().unwrap(), b"x").is_err());
    }

    #[test]
    fn adopted_by_the_manager_only() {
        // `handover` (pid 50) still runs: not yet.
        assert!(!adopted(50, Some(10), 50));
        // Reparented to the user manager.
        assert!(adopted(10, Some(10), 50));
        // Reparented elsewhere (a subreaper that is not the manager): wait.
        assert!(!adopted(1, Some(10), 50));
        // `ExecStart`'s own process: adopted from the start.
        assert!(adopted(10, Some(10), 10));
        // No MANAGERPID: any other parent.
        assert!(!adopted(50, None, 50));
        assert!(adopted(1, None, 50));
    }
}
