//! `spectra-music` (083): the service and its command line. Arguments are
//! read by hand (a handful of words; no argument parser in the music app).

mod app;
mod control;
mod handover;
mod login;
pub(crate) mod oauth;
mod words;

use std::path::PathBuf;

use anyhow::{Context, bail};
use spectra_music_core::paths;

pub const USAGE: &str = "\
spectra-music: Spectra's music app and its service (083)

usage: spectra-music <command>
  serve [--take-over [--replace <pid>]]
                           run the service (the app and Spectra start it)
  app [open|toggle|close|quit] [--qs <path>] [--shell-dir <dir>]
                           the app window (started when none runs; close
                           hides it, quit ends the app)
  login <url> [--kind subsonic|audiobookshelf] [--user <u>] [--proxy basic] [--name <n>]
        [--token] [--redirect app|paste|<address>]
                           log in to a Subsonic server (Navidrome), or to
                           Audiobookshelf in the browser (its OpenID login;
                           --token: paste an API token); prints the config
                           lines (never writes the config)
  logout [<name>]          delete an account's passwords from the keyring
  status                   connection, library and what plays
  libraries [<account>]    the servers' libraries (names and ids for
                           hide_libraries / separate_libraries)
  sync [--full]            sync the library now (what changed; --full: everything); waits
  play | pause | toggle | next | prev
  restart                  a new service takes over and plays on
  handover                 the same, always started here (not through
                           systemd): the systemd unit's reload (108)
  quit                     stop the service (and playback)

config: SPECTRA_MUSIC_CONFIG, else ~/.config/spectra/music.toml, else the
[music] table of Spectra's ~/.config/spectra/config.toml
";

/// One parsed command line.
#[derive(Debug, PartialEq)]
pub enum Cmd {
    Serve {
        take_over: bool,
        /// `--replace <pid>` (108 addendum): the service the take-over was
        /// asked for; another one there by now means it was done already.
        replaces: Option<u32>,
    },
    App(spectra_qsapp::Args),
    Login(login::Args),
    /// `login --callback <address>`: the `spectramusic://` handler (086).
    LoginCallback(String),
    Logout {
        name: String,
    },
    Status,
    /// `libraries [account]` (086).
    Libraries(Option<String>),
    /// `sync [--full]`.
    Sync {
        full: bool,
    },
    Action(&'static str),
    Restart,
    /// `handover` (108): restart, started directly (the unit's ExecReload).
    Handover,
    Quit,
    Help,
}

const DEFAULT_ACCOUNT: &str = "navidrome";

pub fn parse(args: Vec<String>) -> anyhow::Result<Cmd> {
    let mut it = args.into_iter().peekable();
    let Some(cmd) = it.next() else {
        return Ok(Cmd::Help);
    };
    let c = match cmd.as_str() {
        "-h" | "--help" | "help" => Cmd::Help,
        "serve" => serve_args(it.by_ref())?,
        "app" => Cmd::App(spectra_qsapp::Args::parse(it.by_ref())?),
        "login" => login::parse(it.by_ref().collect::<Vec<_>>().into_iter())?,
        "logout" => Cmd::Logout {
            name: it.next().unwrap_or_else(|| DEFAULT_ACCOUNT.into()),
        },
        "status" => Cmd::Status,
        "libraries" => Cmd::Libraries(it.next()),
        "sync" => Cmd::Sync {
            full: it.next_if_eq("--full").is_some(),
        },
        "play" => Cmd::Action("resume"),
        "pause" => Cmd::Action("pause"),
        "toggle" => Cmd::Action("toggle"),
        "next" => Cmd::Action("next"),
        "prev" => Cmd::Action("prev"),
        "restart" => Cmd::Restart,
        "handover" => Cmd::Handover,
        "quit" => Cmd::Quit,
        other => bail!("unknown command {other} (spectra-music --help)"),
    };
    if !matches!(
        c,
        Cmd::App(_)
            | Cmd::Login(_)
            | Cmd::LoginCallback(_)
            | Cmd::Logout { .. }
            | Cmd::Serve { .. }
    ) && let Some(a) = it.next()
    {
        bail!("{cmd}: unexpected argument {a}");
    }
    Ok(c)
}

/// `serve [--take-over [--replace <pid>]]`.
fn serve_args(it: &mut impl Iterator<Item = String>) -> anyhow::Result<Cmd> {
    let (mut take_over, mut replaces) = (false, None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--take-over" => take_over = true,
            "--replace" => {
                let pid = it.next().context("serve: --replace needs a pid")?;
                replaces = Some(pid.parse().context("serve: --replace needs a pid")?);
            }
            _ => bail!("serve: unknown argument {a}"),
        }
    }
    if replaces.is_some() && !take_over {
        bail!("serve: --replace goes with --take-over");
    }
    Ok(Cmd::Serve {
        take_over,
        replaces,
    })
}

fn state_dir() -> anyhow::Result<PathBuf> {
    paths::state_dir(&paths::env).context("HOME is unset; set XDG_STATE_HOME")
}

/// The service's socket; without a runtime dir, in the state dir.
pub fn socket() -> anyhow::Result<PathBuf> {
    match paths::socket(&paths::env) {
        Some(s) => Ok(s),
        None => Ok(state_dir()?.join("service.sock")),
    }
}

fn control_paths() -> anyhow::Result<control::Paths> {
    Ok(control::Paths {
        socket: socket()?,
        log: state_dir()?.join("service.log"),
    })
}

/// Runs a command other than `serve` (main runs that).
pub async fn run(cmd: Cmd) -> anyhow::Result<()> {
    match cmd {
        Cmd::Help => print!("{USAGE}"),
        Cmd::Serve { .. } => unreachable!("main runs serve"),
        Cmd::App(args) => spectra_qsapp::command(&app::SPEC, args, &state_dir()?.join("app.log"))?,
        Cmd::Login(a) => login::login(a).await?,
        Cmd::LoginCallback(address) => login::callback(&address).await?,
        Cmd::Logout { name } => login::logout(&name).await?,
        Cmd::Status => control::status(&control_paths()?).await?,
        Cmd::Libraries(a) => control::libraries(&control_paths()?, a).await?,
        Cmd::Sync { full } => control::sync(&control_paths()?, full).await?,
        Cmd::Action(a) => control::action(&control_paths()?, a).await?,
        Cmd::Restart => control::restart(&control_paths()?).await?,
        Cmd::Handover => handover::run(&control_paths()?).await?,
        Cmd::Quit => control::quit(&control_paths()?).await?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> anyhow::Result<Cmd> {
        parse(a.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn commands_parse() {
        assert_eq!(p(&[]).unwrap(), Cmd::Help);
        let serve = |take_over, replaces| Cmd::Serve {
            take_over,
            replaces,
        };
        assert_eq!(p(&["serve"]).unwrap(), serve(false, None));
        assert_eq!(p(&["serve", "--take-over"]).unwrap(), serve(true, None));
        assert_eq!(
            p(&["serve", "--take-over", "--replace", "42"]).unwrap(),
            serve(true, Some(42))
        );
        assert!(p(&["serve", "--replace", "42"]).is_err());
        assert!(p(&["serve", "--take-over", "--replace"]).is_err());
        assert!(p(&["serve", "--take-over", "--replace", "x"]).is_err());
        assert_eq!(p(&["play"]).unwrap(), Cmd::Action("resume"));
        assert_eq!(p(&["handover"]).unwrap(), Cmd::Handover);
        assert_eq!(p(&["libraries"]).unwrap(), Cmd::Libraries(None));
        assert_eq!(
            p(&["libraries", "books"]).unwrap(),
            Cmd::Libraries(Some("books".into()))
        );
        assert!(p(&["libraries", "a", "b"]).is_err());
        assert_eq!(
            p(&[
                "login",
                "https://m.invalid",
                "--proxy",
                "basic",
                "--user",
                "me"
            ])
            .unwrap(),
            Cmd::Login(login::Args {
                url: "https://m.invalid".into(),
                user: Some("me".into()),
                proxy: true,
                name: "navidrome".into(),
                ..Default::default()
            })
        );
        assert_eq!(
            p(&["login", "https://a.invalid", "--kind", "audiobookshelf"]).unwrap(),
            Cmd::Login(login::Args {
                url: "https://a.invalid".into(),
                name: "audiobookshelf".into(),
                abs: true,
                ..Default::default()
            })
        );
        assert!(matches!(
            p(&[
                "login",
                "u",
                "--kind",
                "audiobookshelf",
                "--token",
                "--redirect",
                "paste"
            ])
            .unwrap(),
            Cmd::Login(login::Args {
                token: true,
                redirect: Some(_),
                ..
            })
        ));
        assert!(p(&["login", "u", "--token"]).is_err());
        assert_eq!(
            p(&["login", "--callback", "spectramusic://oauth?code=c"]).unwrap(),
            Cmd::LoginCallback("spectramusic://oauth?code=c".into())
        );
        assert!(p(&["login", "https://a.invalid", "--kind", "ftp"]).is_err());
        assert_eq!(
            p(&["logout"]).unwrap(),
            Cmd::Logout {
                name: "navidrome".into()
            }
        );
        assert_eq!(
            p(&["app", "toggle", "--qs", "/q"]).unwrap(),
            Cmd::App(spectra_qsapp::Args {
                verb: spectra_qsapp::Verb::Toggle,
                qs: Some("/q".into()),
                shell_dir: None
            })
        );
        assert_eq!(
            p(&["app", "quit"]).unwrap(),
            Cmd::App(spectra_qsapp::Args {
                verb: spectra_qsapp::Verb::Quit,
                qs: None,
                shell_dir: None
            })
        );
        assert!(p(&["login"]).is_err());
        assert!(p(&["login", "u", "--proxy", "digest"]).is_err());
        assert!(p(&["status", "extra"]).is_err());
        assert!(p(&["dance"]).is_err());
    }
}
