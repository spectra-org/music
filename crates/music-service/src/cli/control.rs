//! `spectra-music status|sync|play|…|quit|restart`: straight to the
//! service's socket. Controls start the service when none answers; status
//! and quit never do.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, bail};
use spectra_music_core::launch;
use spectra_music_core::model::MusicInfo;
use spectra_music_core::protocol::{ClientMsg, ServerMsg, line};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines, NextLine};
use spectra_rt::net::UnixStream;
use spectra_rt::time::timeout;

use super::words;

/// Where things are.
pub struct Paths {
    pub socket: PathBuf,
    /// The service's log (music/service.log in the state dir).
    pub log: PathBuf,
}

pub struct Link {
    lines: Lines<BufReader<UnixStream>>,
    w: UnixStream,
    pub pid: u32,
}

impl Link {
    async fn connect(sock: &Path) -> std::io::Result<Link> {
        let s = UnixStream::connect(sock).await?;
        let mut l = Link {
            lines: BufReader::new(s.clone()).lines(),
            w: s,
            pid: 0,
        };
        l.w.write_all(
            line(&ClientMsg::Hello {
                client: "cli".into(),
            })
            .as_bytes(),
        )
        .await?;
        Ok(l)
    }

    async fn next(&mut self) -> anyhow::Result<ServerMsg> {
        loop {
            let Some(l) = self.lines.next_line().await? else {
                bail!("the music service closed the connection");
            };
            if let Ok(m) = serde_json::from_str::<ServerMsg>(&l) {
                if let ServerMsg::Hello { pid, .. } = m {
                    self.pid = pid;
                }
                return Ok(m);
            }
        }
    }

    /// The next state.
    async fn state(&mut self) -> anyhow::Result<MusicInfo> {
        let wait = timeout(Duration::from_secs(10), async {
            loop {
                if let ServerMsg::State { music } = self.next().await? {
                    return anyhow::Ok(*music);
                }
            }
        });
        wait.await
            .map_err(|_| anyhow::anyhow!("the music service sent no state within 10 s"))?
    }

    async fn send(&mut self, m: &ClientMsg) -> anyhow::Result<()> {
        Ok(self.w.write_all(line(m).as_bytes()).await?)
    }
}

/// Starts the service (`<this binary> serve [args]`): detached, or through
/// its systemd unit when one owns it.
pub fn start(p: &Paths, args: &[&str]) -> anyhow::Result<()> {
    let exe = std::env::current_exe().context("finding this executable")?;
    let mut a = vec!["serve"];
    a.extend_from_slice(args);
    launch::start_service(&spectra_music_core::paths::env, &exe, &a, &p.log)
        .context("starting the music service")
}

/// The running service, else one started now.
async fn connect_or_start(p: &Paths) -> anyhow::Result<Link> {
    if let Ok(l) = Link::connect(&p.socket).await {
        return Ok(l);
    }
    start(p, &[])?;
    for _ in 0..100 {
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        if let Ok(l) = Link::connect(&p.socket).await {
            return Ok(l);
        }
    }
    bail!(
        "the music service did not come up (log: {})",
        p.log.display()
    )
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub async fn status(p: &Paths) -> anyhow::Result<()> {
    let Ok(mut l) = Link::connect(&p.socket).await else {
        println!(
            "the music service is not running (it starts with the app or `spectra-music play`)"
        );
        return Ok(());
    };
    print!("{}", words::format_status(&l.state().await?, now_ms()));
    Ok(())
}

/// `libraries [account]`: the servers' libraries, once the accounts
/// have answered (up to 10 s).
pub async fn libraries(p: &Paths, account: Option<String>) -> anyhow::Result<()> {
    let mut l = connect_or_start(p).await?;
    let mut m = l.state().await?;
    let waiting = |m: &MusicInfo| m.accounts.iter().any(|a| a.status == "connecting");
    let _ = timeout(Duration::from_secs(10), async {
        while waiting(&m) {
            m = l.state().await?;
        }
        anyhow::Ok(())
    })
    .await;
    print!("{}", words::format_libraries(&m, account.as_deref())?);
    Ok(())
}

fn refusal(e: &str) -> String {
    match e {
        "disabled" => "music is off: set enable = true (music.toml or [music])".into(),
        "no_account" => "no account: run `spectra-music login <url>`".into(),
        "bad_request" => "nothing to do (is anything queued?)".into(),
        "player" => "the player is not running (it starts with the next play)".into(),
        other => format!("music: {other}"),
    }
}

/// A player action; waits for the answer.
pub async fn action(p: &Paths, action: &str) -> anyhow::Result<()> {
    let mut l = connect_or_start(p).await?;
    l.state().await?;
    l.send(&ClientMsg::Music(
        spectra_music_core::model::MusicActionReq {
            req: Some("cli".into()),
            action: action.into(),
            ..Default::default()
        },
    ))
    .await?;
    let done = timeout(Duration::from_secs(10), async {
        loop {
            if let ServerMsg::MusicDone(d) = l.next().await? {
                return anyhow::Ok(d);
            }
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("the music service did not answer within 10 s"))??;
    if !done.ok {
        bail!(refusal(done.error.as_deref().unwrap_or("failed")));
    }
    Ok(())
}

/// `sync [--full]`: a library sync (what changed; `full`: everything);
/// waits for it to end.
pub async fn sync(p: &Paths, full: bool) -> anyhow::Result<()> {
    let mut l = connect_or_start(p).await?;
    l.state().await?;
    l.send(&ClientMsg::Music(
        spectra_music_core::model::MusicActionReq {
            req: Some("cli".into()),
            action: "sync".into(),
            mode: full.then(|| "full".into()),
            ..Default::default()
        },
    ))
    .await?;
    let (mut started, mut asked) = (false, false);
    let end = timeout(Duration::from_secs(3600), async {
        loop {
            match l.next().await? {
                ServerMsg::MusicDone(d) => {
                    if !d.ok {
                        let e = d.error.unwrap_or_else(|| "failed".into());
                        bail!(match e.as_str() {
                            "disabled" | "no_account" => refusal(&e),
                            other => format!("music: can't sync: {other}"),
                        });
                    }
                    eprintln!("syncing the library…");
                    asked = true;
                }
                ServerMsg::State { music } => {
                    let lib = music.library;
                    // Ends with the sync, or when the server can't be reached
                    // for it (offline or refused without starting).
                    if lib.status == "syncing" {
                        started = true;
                    } else if started
                        || (asked && matches!(lib.status.as_str(), "offline" | "error"))
                    {
                        return anyhow::Ok(lib);
                    }
                }
                _ => {}
            }
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("the sync did not end within an hour"))??;
    print!("{}", words::library_line(&end, now_ms()));
    if end.status != "ok" {
        bail!("the sync did not finish ({})", end.status);
    }
    Ok(())
}

/// `quit`: the service saves and stops (mpv too); waits until it is gone.
pub async fn quit(p: &Paths) -> anyhow::Result<()> {
    let Ok(mut l) = Link::connect(&p.socket).await else {
        println!("The music service is not running.");
        return Ok(());
    };
    l.send(&ClientMsg::Quit { handover: false }).await?;
    let gone = timeout(Duration::from_secs(5), async {
        while l.next().await.is_ok() {}
    })
    .await;
    if gone.is_err() {
        bail!("the music service did not stop within 5 s");
    }
    println!("The music service stopped; the app or the next play starts it again.");
    Ok(())
}

/// Who answers on the socket now: its hello's pid and build. `None` also
/// for one that closes before it says hello (it is just going).
pub async fn holder(sock: &Path) -> anyhow::Result<Option<(u32, launch::Build)>> {
    let Ok(mut l) = Link::connect(sock).await else {
        return Ok(None);
    };
    while let Ok(m) = l.next().await {
        if let ServerMsg::Hello {
            pid, build, exe, ..
        } = m
        {
            return Ok(Some((pid, launch::Build { exe, id: build })));
        }
    }
    Ok(None)
}

/// `restart`: a new service (this binary) takes over and carries on
/// playing (080's handover); picks up a rebuilt or updated one, or starts
/// mpv again. Under the systemd unit through it (`reload-or-restart`,
/// whose reload is `handover`, told to go ahead even on the same build).
pub async fn restart(p: &Paths) -> anyhow::Result<()> {
    let old = holder(&p.socket).await?.map(|(pid, _)| pid);
    if launch::managed(&spectra_music_core::paths::env) {
        super::handover::force(&p.socket);
    }
    start(p, &["--take-over"])?;
    for _ in 0..100 {
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        if let Ok(mut l) = Link::connect(&p.socket).await
            && l.next().await.is_ok()
            && Some(l.pid) != old
        {
            println!("The music service restarted (pid {}).", l.pid);
            return Ok(());
        }
    }
    bail!(
        "no new music service within 10 s (log: {})",
        p.log.display()
    )
}
