//! `spectra-music` (083): see `cli::USAGE`.

use std::sync::Arc;

use spectra_music::cli::{self, Cmd};
use spectra_music::{engine, player, run, service};
use spectra_music_core::{config, paths};

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = cli::parse(args).and_then(|cmd| {
        spectra_rt::block_on(async move {
            match cmd {
                Cmd::Serve {
                    take_over,
                    replaces,
                } => serve(take_over, replaces).await,
                other => cli::run(other).await,
            }
        })
    });
    match r {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("spectra-music: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// mpv (072): `SPECTRA_MPV_ARGS` (whitespace-separated) adds options, e.g.
/// `--ao=null` for silent checks; `SPECTRA_MPV_LOG=1` writes mpv's verbose
/// log, redacted, to music/mpv.log in the state dir. Its IPC sockets go to
/// `$XDG_RUNTIME_DIR/spectra` (else the state dir).
fn mpv(state: &std::path::Path) -> player::Mpv {
    let rt = match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(d) if !d.is_empty() => std::path::PathBuf::from(d).join("spectra"),
        _ => state.to_path_buf(),
    };
    let mut m = player::Mpv::new(rt);
    if let Ok(a) = std::env::var("SPECTRA_MPV_ARGS") {
        m.extra_args = a.split_whitespace().map(String::from).collect();
    }
    if std::env::var("SPECTRA_MPV_LOG").is_ok_and(|v| !v.is_empty() && v != "0") {
        m.log = Some(state.join("mpv.log"));
    }
    m
}

async fn serve(take_over: bool, replaces: Option<u32>) -> anyhow::Result<()> {
    let dir = paths::state_dir(&paths::env)
        .ok_or_else(|| anyhow::anyhow!("HOME is unset; set XDG_STATE_HOME"))?;
    let transport = spectra_music::system_transport();
    let clock = spectra_music::system_clock();
    let lrclib = std::env::var("SPECTRA_LRCLIB_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| spectra_music::lyrics::lrclib::URL.into());
    let secrets: Arc<dyn spectra_secret::SecretStore> =
        Arc::new(spectra_secret::Keyring::session("Spectra music"));
    let deps = {
        let (transport, clock) = (transport.clone(), clock.clone());
        move |host| run::Deps {
            transport: transport.clone(),
            secrets: secrets.clone(),
            host,
            clock: clock.clone(),
            salt: spectra_music::subsonic::random_salt(),
            source: None,
            lrclib: lrclib.clone(),
        }
    };
    service::serve(service::Opts {
        socket: cli::socket()?,
        legacy: paths::legacy_player_socket(&paths::env),
        engine: engine::Deps {
            transport,
            player: Arc::new(mpv(&dir)),
            mpris: engine::MprisMode::Session,
            clock,
            salt: spectra_music::subsonic::random_salt(),
            source: None,
        },
        dir,
        take_over,
        replaces,
        deps: Box::new(deps),
        source: Box::new(|| config::source(&paths::env)),
        shutdown: spectra_servicekit::signal::shutdown()?,
    })
    .await
}
