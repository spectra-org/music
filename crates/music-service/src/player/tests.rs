//! Player tests: `Media` hides its URL; the mpv adapter against a missing
//! binary, one without IPC, and a real silent mpv.

use std::process::Stdio;
use std::time::Duration;

use spectra_rt::sync::mpsc;

use super::*;

pub(super) fn media(token: u64, url: &str) -> Media {
    Media {
        token,
        url: url.into(),
        start: 0.0,
    }
}

#[test]
fn media_debug_hides_the_url() {
    assert!(!format!("{:?}", media(1, "https://m/rest/stream?t=secret")).contains("secret"));
}

/// A silent mono 16-bit WAV of `secs` seconds.
fn silent_wav(path: &std::path::Path, secs: f32) {
    let rate: u32 = 8000;
    let n = (rate as f32 * secs) as u32;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 2).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 2).to_le_bytes());
    b.resize(b.len() + (n * 2) as usize, 0);
    std::fs::write(path, b).unwrap();
}

async fn first_death(mpv: Mpv) -> PlayerFail {
    let (etx, mut erx) = mpsc::unbounded_channel();
    let _tx = mpv.start(
        Setup {
            volume: 50,
            ..Default::default()
        },
        etx,
    );
    let e = spectra_rt::time::timeout(Duration::from_secs(15), erx.recv())
        .await
        .unwrap();
    match e {
        Some(PlayerEvent::Died(why)) => why,
        other => panic!("{other:?}"),
    }
}

/// No mpv on PATH: says so (not a silent "playing").
#[spectra_rt::test]
async fn missing_binary_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let mut mpv = Mpv::new(dir.path().join("run"));
    mpv.binary = dir.path().join("no-such-mpv");
    assert_eq!(first_death(mpv).await, PlayerFail::NotFound);
}

/// A binary that never opens the IPC socket.
#[spectra_rt::test]
async fn no_ipc_socket_is_no_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let mut mpv = Mpv::new(dir.path().join("run"));
    mpv.binary = "true".into();
    assert_eq!(first_death(mpv).await, PlayerFail::NoIpc);
}

fn mpv_on_path() -> bool {
    std::process::Command::new("mpv")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A real mpv, silent (`--ao=null`), on generated files: plays one
/// track, switches to the queued next one, then goes idle.
#[spectra_rt::test]
async fn real_mpv_plays_gapless_and_idles() {
    if !mpv_on_path() {
        eprintln!("mpv not on PATH; skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
    silent_wav(&a, 0.6);
    silent_wav(&b, 0.6);
    let mut mpv = Mpv::new(dir.path().join("run"));
    mpv.extra_args = vec!["--ao=null".into()];
    let (etx, mut erx) = mpsc::unbounded_channel();
    let tx = mpv.start(
        Setup {
            headers: vec!["X-Test: 1".into()],
            volume: 40,
            audio_rate: 0,
        },
        etx,
    );
    let mut seen = Vec::new();
    let ok = spectra_rt::time::timeout(Duration::from_secs(20), async {
        while let Some(e) = erx.recv().await {
            match &e {
                PlayerEvent::Ready => {
                    tx.send(PlayerCmd::Load {
                        media: media(1, a.to_str().unwrap()),
                        next: Some(media(2, b.to_str().unwrap())),
                        paused: false,
                    })
                    .unwrap();
                }
                PlayerEvent::Started(_) => seen.push(e.clone()),
                PlayerEvent::Idle if seen.len() == 2 => return true,
                PlayerEvent::Died(_) => return false,
                _ => {}
            }
        }
        false
    })
    .await;
    assert_eq!(ok, Ok(true), "{seen:?}");
    assert_eq!(seen, vec![PlayerEvent::Started(1), PlayerEvent::Started(2)]);
    drop(tx);
}
