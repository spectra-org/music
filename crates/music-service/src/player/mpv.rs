//! `Mpv`: mpv as a supervised child process (restarted with backoff when
//! it dies), talking JSON IPC over a Unix socket.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use spectra_rt::net::UnixStream;
use spectra_rt::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::{Player, PlayerCmd, PlayerEvent, PlayerFail, Setup};

mod args;
mod ipc;
mod log;

pub use args::mpv_args;
use ipc::session;
use log::write_log;

/// mpv as a child process (`--idle --no-video`, JSON IPC).
#[derive(Clone, Debug)]
pub struct Mpv {
    pub binary: PathBuf,
    /// Where the IPC sockets go (the runtime dir).
    pub dir: PathBuf,
    /// Added last (tests: `--ao=null`).
    pub extra_args: Vec<String>,
    /// `SPECTRA_MPV_LOG=1`: mpv's verbose log goes here (`music/mpv.log`),
    /// credentials and tags left out (`redact`).
    pub log: Option<PathBuf>,
}

impl Mpv {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            binary: mpv_binary(),
            dir,
            extra_args: Vec::new(),
            log: None,
        }
    }
}

const RETRY_FIRST: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);
const CONNECT_WAIT: Duration = Duration::from_secs(5);

static SOCKETS: AtomicU64 = AtomicU64::new(0);

impl Player for Mpv {
    fn start(
        &self,
        setup: Setup,
        events: UnboundedSender<PlayerEvent>,
    ) -> UnboundedSender<PlayerCmd> {
        let (tx, rx) = mpsc::unbounded_channel();
        spectra_rt::spawn(supervise(self.clone(), setup, rx, events));
        tx
    }
}

pub(super) enum Exit {
    Closed,
    Died(PlayerFail),
}

async fn supervise(
    mpv: Mpv,
    setup: Setup,
    mut rx: UnboundedReceiver<PlayerCmd>,
    events: UnboundedSender<PlayerEvent>,
) {
    let Setup {
        headers,
        mut volume,
        audio_rate,
    } = setup;
    let mut wait = RETRY_FIRST;
    loop {
        let started = spectra_rt::time::Instant::now();
        match run_once(&mpv, &headers, audio_rate, &mut volume, &mut rx, &events).await {
            Exit::Closed => return,
            Exit::Died(why) => {
                let _ = events.send(PlayerEvent::Died(why));
                if started.elapsed() > RETRY_MAX {
                    wait = RETRY_FIRST;
                }
                // Meanwhile only the volume is kept; the module reloads on Ready.
                let sleep = spectra_rt::time::sleep(wait);
                let mut sleep = std::pin::pin!(sleep);
                loop {
                    spectra_rt::select! {
                        () = &mut sleep => break,
                        c = rx.recv() => match c {
                            None => return,
                            Some(PlayerCmd::Volume(v)) => volume = v,
                            Some(_) => {}
                        },
                    }
                }
                wait = (wait * 2).min(RETRY_MAX);
            }
        }
    }
}

/// One mpv run: until it dies (or the module drops the sender).
async fn run_once(
    mpv: &Mpv,
    headers: &[String],
    audio_rate: u32,
    volume: &mut u8,
    rx: &mut UnboundedReceiver<PlayerCmd>,
    events: &UnboundedSender<PlayerEvent>,
) -> Exit {
    let n = SOCKETS.fetch_add(1, Ordering::Relaxed);
    if std::fs::create_dir_all(&mpv.dir).is_err() {
        eprintln!("music: player: cannot create the socket directory");
        return Exit::Died(PlayerFail::Start);
    }
    let sock = mpv.dir.join(format!("mpv-{}-{n}.sock", std::process::id()));
    let _ = std::fs::remove_file(&sock);
    let mut std_cmd = std::process::Command::new(&mpv.binary);
    std_cmd
        .args(mpv_args(audio_rate, mpv.log.is_some()))
        .arg(format!("--input-ipc-server={}", sock.display()))
        .args(&mpv.extra_args);
    // mpv dies with its parent even when it is killed hard or exits without
    // dropping its tasks, where kill_on_drop never runs.
    // SAFETY: only an async-signal-safe prctl between fork and exec.
    unsafe {
        use std::os::unix::process::CommandExt;
        std_cmd.pre_exec(|| {
            rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::TERM))
                .map_err(Into::into)
        });
    }
    let mut cmd = spectra_rt::process::Command::from(std_cmd);
    // On the async command: it sets every stream it was not told about to
    // inherit, also ones set on the std command before.
    cmd.kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(if mpv.log.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("music: player: mpv did not start ({})", e.kind());
            return Exit::Died(if e.kind() == std::io::ErrorKind::NotFound {
                PlayerFail::NotFound
            } else {
                PlayerFail::Start
            });
        }
    };
    if let (Some(log), Some(out)) = (&mpv.log, child.stdout.take()) {
        spectra_rt::spawn(write_log(log.clone(), out));
    }
    let stream = {
        let deadline = spectra_rt::time::Instant::now() + CONNECT_WAIT;
        loop {
            if let Ok(s) = UnixStream::connect(&sock).await {
                // Connected: the file is not needed any more (and is not
                // left behind when the daemon is killed).
                let _ = std::fs::remove_file(&sock);
                break s;
            }
            if matches!(child.try_status(), Ok(Some(_)))
                || spectra_rt::time::Instant::now() > deadline
            {
                eprintln!("music: player: mpv did not open its IPC socket");
                let _ = std::fs::remove_file(&sock);
                return Exit::Died(PlayerFail::NoIpc);
            }
            spectra_rt::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let exit = session(stream.clone(), stream, headers, volume, rx, events).await;
    drop(child);
    let _ = std::fs::remove_file(&sock);
    exit
}

#[cfg(test)]
mod tests;

/// Which mpv to run, so it is found however the service was started (from a
/// terminal, the app, the daemon): `SPECTRA_MPV`, else `mpv` on PATH, else
/// the path baked in at build time (`SPECTRA_MPV_FALLBACK`, set by the dev
/// shell; the package's wrapper puts mpv on PATH anyway), else plain `mpv`.
pub fn mpv_binary() -> PathBuf {
    pick_mpv(
        std::env::var_os("SPECTRA_MPV"),
        std::env::var_os("PATH"),
        option_env!("SPECTRA_MPV_FALLBACK"),
    )
}

fn pick_mpv(
    env: Option<std::ffi::OsString>,
    path: Option<std::ffi::OsString>,
    baked: Option<&str>,
) -> PathBuf {
    if let Some(p) = env.filter(|p| !p.is_empty()) {
        return p.into();
    }
    if let Some(path) = path {
        for dir in std::env::split_paths(&path) {
            let c = dir.join("mpv");
            if c.is_file() {
                return c;
            }
        }
    }
    match baked {
        Some(b) if std::path::Path::new(b).is_file() => b.into(),
        _ => "mpv".into(),
    }
}

#[cfg(test)]
mod pick_tests {
    use super::pick_mpv;

    #[test]
    fn env_wins_then_path_then_baked() {
        let d = tempfile::tempdir().unwrap();
        let on_path = d.path().join("mpv");
        std::fs::write(&on_path, "").unwrap();
        let baked = d.path().join("baked-mpv");
        std::fs::write(&baked, "").unwrap();
        let b = baked.to_str().unwrap();
        assert_eq!(
            pick_mpv(Some("/x/mpv".into()), None, Some(b)),
            std::path::PathBuf::from("/x/mpv")
        );
        assert_eq!(
            pick_mpv(None, Some(d.path().as_os_str().into()), Some(b)),
            on_path
        );
        assert_eq!(pick_mpv(None, Some("/nonexistent".into()), Some(b)), baked);
        assert_eq!(
            pick_mpv(None, None, Some("/nope")),
            std::path::PathBuf::from("mpv")
        );
    }
}
