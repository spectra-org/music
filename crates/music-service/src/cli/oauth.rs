//! The browser login's plumbing on this machine: the browser opened
//! with `xdg-open`, the address the `spectramusic://` link handler hands
//! back (`spectra-music login --callback <address>`, over a Unix socket
//! the waiting login listens on), and pasted lines.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use spectra_rt::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use spectra_rt::net::{UnixListener, UnixStream};
use spectra_rt::sync::mpsc::UnboundedSender;

/// The desktop entry that handles `spectramusic://` (nix/package.nix).
pub const HANDLER: &str = "spectra-music-login.desktop";

/// Longest address taken from the socket.
const MAX: u64 = 16 * 1024;

/// Removes the socket when the login ends.
pub struct Listening(PathBuf, spectra_rt::JoinHandle<()>);

impl Drop for Listening {
    fn drop(&mut self) {
        self.1.abort();
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Listens at `path`; every line a handler sends goes to `tx`. Another
/// login that waits there is an error; a stale socket is replaced.
pub async fn listen(path: &Path, tx: UnboundedSender<String>) -> io::Result<Listening> {
    if path.exists() {
        if UnixStream::connect(path).await.is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "another spectra-music login is waiting",
            ));
        }
        std::fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    let task = spectra_rt::spawn(async move {
        while let Ok((s, _)) = listener.accept().await {
            let tx = tx.clone();
            drop(spectra_rt::spawn(async move {
                let (r, mut w) = (s.clone(), s);
                let mut line = String::new();
                let mut r = BufReader::new(r.take(MAX));
                if r.read_line(&mut line).await.is_ok() && !line.trim().is_empty() {
                    let _ = tx.send(line.trim().to_string());
                    let _ = w.write_all(b"ok\n").await;
                }
            }));
        }
    });
    Ok(Listening(path.to_path_buf(), task))
}

/// The handler's side: hands `address` to the waiting login.
pub async fn forward(path: &Path, address: &str) -> io::Result<()> {
    let mut s = UnixStream::connect(path).await.map_err(|_| {
        io::Error::new(
            io::ErrorKind::NotConnected,
            "no spectra-music login is waiting",
        )
    })?;
    s.write_all(format!("{}\n", address.trim()).as_bytes())
        .await?;
    let mut ok = String::new();
    BufReader::new(s).read_line(&mut ok).await?;
    Ok(())
}

/// Pasted lines (stdin) go to `tx`, on a thread of their own.
pub fn paste(tx: UnboundedSender<String>) {
    std::thread::spawn(move || {
        for line in io::stdin().lines() {
            let Ok(l) = line else { break };
            if tx.send(l).is_err() {
                break;
            }
        }
    });
}

/// The browser: `$BROWSER` when set (a command; `%s` is the address, else
/// it goes last), else `xdg-open`. Not waited for (reaped on a thread).
pub fn open(url: &str) -> io::Result<()> {
    let browser = std::env::var("BROWSER")
        .ok()
        .filter(|b| !b.trim().is_empty());
    let mut c = command(browser.as_deref(), url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || c.wait());
    Ok(())
}

fn command(browser: Option<&str>, url: &str) -> Command {
    let Some(b) = browser else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        return c;
    };
    let mut words = b.split_whitespace();
    let mut c = Command::new(words.next().unwrap_or("xdg-open"));
    let mut placed = false;
    for w in words {
        if w.contains("%s") {
            placed = true;
            c.arg(w.replace("%s", url));
        } else {
            c.arg(w);
        }
    }
    if !placed {
        c.arg(url);
    }
    c
}

/// Whether the link handler hands `address` to a waiting login: our own
/// `spectramusic://`, or Audiobookshelf's default return address
/// (`audiobookshelf://oauth`) carrying a `state`. The login uses only one
/// whose state is its own; anything else is never passed on.
pub fn takes(address: &str) -> bool {
    let a = address.trim();
    let lower = a.to_ascii_lowercase();
    if lower.starts_with("spectramusic://") {
        return true;
    }
    lower.starts_with("audiobookshelf://oauth")
        && crate::login::abs::pkce::param(a, "state").is_some_and(|s| !s.is_empty())
}
/// Whether the `spectramusic://` handler is installed (its desktop entry
/// in `$XDG_DATA_HOME` or `$XDG_DATA_DIRS`).
pub fn handler_installed(env: &dyn Fn(&str) -> Option<OsString>) -> bool {
    let set = |k: &str| env(k).filter(|v| !v.is_empty());
    let home = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let dirs = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    home.into_iter()
        .chain(std::env::split_paths(&dirs))
        .any(|d| d.join("applications").join(HANDLER).is_file())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use spectra_rt::sync::mpsc;

    use super::*;

    #[spectra_rt::test]
    async fn handler_hands_back_once_listening() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("login.sock");
        assert!(forward(&path, "x").await.is_err());
        let (tx, mut rx) = mpsc::unbounded_channel();
        let guard = listen(&path, tx.clone()).await.unwrap();
        forward(&path, " spectramusic://oauth?code=c&state=s\n")
            .await
            .unwrap();
        assert_eq!(
            rx.recv().await.as_deref(),
            Some("spectramusic://oauth?code=c&state=s")
        );
        // A second login is refused while this one waits.
        let e = listen(&path, tx.clone()).await.err().unwrap();
        assert_eq!(e.kind(), io::ErrorKind::AddrInUse);
        drop(guard);
        assert!(!path.exists());
    }

    #[spectra_rt::test]
    async fn stale_socket_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("login.sock");
        // A socket file nobody accepts on. Not a dropped `UnixListener`:
        // while another test forks a child (fork copies every fd; CLOEXEC
        // closes them only at exec) the listener stays open in it for a
        // moment, the probe connects and the login is refused. A datagram
        // socket never takes a stream connection.
        drop(std::os::unix::net::UnixDatagram::bind(&path).unwrap());
        assert!(path.exists());
        let (tx, _rx) = mpsc::unbounded_channel();
        let _g = listen(&path, tx).await.unwrap();
        forward(&path, "a").await.unwrap();
    }

    #[test]
    fn browser_command() {
        let args = |c: &Command| -> Vec<String> {
            std::iter::once(c.get_program())
                .chain(c.get_args())
                .map(|a| a.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(args(&command(None, "u")), ["xdg-open", "u"]);
        assert_eq!(
            args(&command(Some("firefox --new-tab"), "u")),
            ["firefox", "--new-tab", "u"]
        );
        assert_eq!(
            args(&command(Some("b -x %s -y"), "u")),
            ["b", "-x", "u", "-y"]
        );
    }

    #[test]
    fn handler_found_in_data_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("b/applications");
        std::fs::create_dir_all(&apps).unwrap();
        let env = |dirs: String| {
            let m: HashMap<&str, OsString> = [
                ("HOME", OsString::from("/nonexistent")),
                ("XDG_DATA_DIRS", dirs.into()),
            ]
            .into();
            move |k: &str| m.get(k).cloned()
        };
        let dirs = format!(
            "{}:{}",
            dir.path().join("a").display(),
            dir.path().join("b").display()
        );
        assert!(!handler_installed(&env(dirs.clone())));
        std::fs::write(apps.join(HANDLER), "").unwrap();
        assert!(handler_installed(&env(dirs)));
    }

    #[test]
    fn the_handler_takes_only_sign_in_addresses() {
        assert!(takes("spectramusic://oauth?code=c&state=s"));
        assert!(takes("audiobookshelf://oauth?code=c&state=s"));
        assert!(takes("audiobookshelf://oauth?error=denied&state=s"));
        // Another app's link to the official phone app: not a sign-in.
        assert!(!takes("audiobookshelf://oauth?code=c"));
        assert!(!takes("audiobookshelf://item/123"));
        assert!(!takes("https://example.invalid/?state=s"));
    }
}
