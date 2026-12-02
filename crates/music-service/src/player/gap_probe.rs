//! A live probe for the gap between tracks (not run by default):
//! `GAP_URLS="<url1> <url2>" GAP_ARGS="--ao=null" cargo test -p spectra-music
//! gap_probe -- --ignored --nocapture` (also GAP_VOLUME, GAP_RATE for
//! `audio_rate`, GAP_LOG, GAP_HEADER). Plays the two through `Mpv` with the
//! engine's commands (Load with the next, SetNext on each start) and prints
//! the longest stall: wall time minus played time between two positions.

use std::time::{Duration, Instant};

use spectra_rt::sync::mpsc;

use super::*;

#[spectra_rt::test]
#[ignore]
async fn gap_probe() {
    let urls: Vec<String> = std::env::var("GAP_URLS")
        .expect("GAP_URLS")
        .split_whitespace()
        .map(String::from)
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let mut mpv = Mpv::new(dir.path().join("run"));
    mpv.extra_args = std::env::var("GAP_ARGS")
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect();
    // GAP_LOG=<file>: mpv's redacted log (as SPECTRA_MPV_LOG).
    mpv.log = std::env::var_os("GAP_LOG").map(Into::into);
    let m = |i: usize| Media {
        token: i as u64 + 1,
        url: urls[i].clone(),
        start: 0.0,
    };
    let (etx, mut erx) = mpsc::unbounded_channel();
    let volume = std::env::var("GAP_VOLUME")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let tx = mpv.start(
        Setup {
            // GAP_HEADER: one stream header (e.g. a proxy's Authorization).
            headers: std::env::var("GAP_HEADER").into_iter().collect(),
            volume,
            audio_rate: std::env::var("GAP_RATE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
        },
        etx,
    );
    let mut current = 0u64;
    let mut offset = 0.0;
    let mut last_dur = 0.0;
    let mut samples: Vec<(Instant, f64)> = Vec::new();
    let mut switched_at = None;
    let mut idle_at = None;
    let _ = spectra_rt::time::timeout(Duration::from_secs(150), async {
        while let Some(e) = erx.recv().await {
            match e {
                PlayerEvent::Ready => tx
                    .send(PlayerCmd::Load {
                        media: m(0),
                        next: (urls.len() > 1).then(|| m(1)),
                        paused: false,
                    })
                    .unwrap(),
                PlayerEvent::Started(t) => {
                    if current != 0 {
                        offset += last_dur;
                        switched_at = Some(samples.len());
                    }
                    current = t;
                    let next = (t as usize) < urls.len();
                    tx.send(PlayerCmd::SetNext(next.then(|| m(t as usize))))
                        .unwrap();
                }
                PlayerEvent::Duration(d) => last_dur = d,
                PlayerEvent::Position(p) if current != 0 => {
                    samples.push((Instant::now(), offset + p))
                }
                PlayerEvent::Idle if current as usize == urls.len() => {
                    idle_at = Some(Instant::now());
                    return;
                }
                _ => {}
            }
        }
    })
    .await;
    // The longest stall after playback began (the first second is the
    // start, not a gap).
    let start = samples.iter().position(|s| s.1 > 0.5).unwrap_or(0);
    let mut worst = (0.0f64, 0.0f64);
    for w in samples[start..].windows(2) {
        let stall = w[1].0.duration_since(w[0].0).as_secs_f64() - (w[1].1 - w[0].1);
        if stall > worst.0 {
            worst = (stall, w[1].1);
        }
    }
    // Wall time from the first position past 0.5 s to idle, minus the
    // audio left from there: what playback lost (plus the output drain).
    if let (Some(s), Some(end)) = (samples.get(start), idle_at) {
        let total = offset + last_dur;
        let over = end.duration_since(s.0).as_secs_f64() - (total - s.1);
        println!("GAP overrun {:.0} ms", over * 1000.0);
    }
    println!(
        "GAP args={:?}: longest stall {:.0} ms at {:.2} s (switch at sample {:?} of {})",
        mpv.extra_args,
        worst.0 * 1000.0,
        worst.1,
        switched_at,
        samples.len()
    );
    drop(tx);
}
