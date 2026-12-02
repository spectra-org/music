//! mpv adapter tests: options, log redaction, IPC encoding and decoding.

use serde_json::{Value, json};

use super::ipc::{Ids, decode, encode};
use super::log::redact;
use super::*;
use crate::player::Media;
use crate::player::tests::media;

/// The output never makes mpv resample at a join: with 0 it
/// follows each file (`weak`), else a fixed rate (`yes`); always float
/// and stereo; the next track prefetched.
#[test]
fn mpv_args_lock_the_output() {
    let a = mpv_args(0, false);
    for want in [
        "--gapless-audio=weak",
        "--audio-format=float",
        "--audio-channels=stereo",
        "--prefetch-playlist=yes",
        "--no-config",
        "--no-terminal",
    ] {
        assert!(a.iter().any(|x| x == want), "{want} in {a:?}");
    }
    assert!(
        !a.iter().any(|x| x.starts_with("--audio-samplerate")),
        "{a:?}"
    );
    let a = mpv_args(48_000, false);
    assert!(a.iter().any(|x| x == "--gapless-audio=yes"), "{a:?}");
    assert!(a.iter().any(|x| x == "--audio-samplerate=48000"), "{a:?}");
    assert!(!a.iter().any(|x| x == "--gapless-audio=weak"), "{a:?}");
    // The log: messages on stdout, verbose, no tags, no status line.
    let a = mpv_args(0, true);
    assert!(!a.iter().any(|x| x == "--no-terminal"), "{a:?}");
    for want in [
        "--terminal=yes",
        "--quiet",
        "--msg-level=all=v",
        "--display-tags=",
    ] {
        assert!(a.iter().any(|x| x == want), "{want} in {a:?}");
    }
}

/// The mpv log never holds credentials: header values and URL queries
/// (Subsonic token and salt, apiKey) are cut.
#[test]
fn log_lines_are_redacted() {
    assert_eq!(
        redact(r#"[cplayer] Set property: http-header-fields=["Authorization: Basic dTpw"] -> 1"#),
        "[cplayer] Set property: http-header-fields=[\"Authorization: <hidden>"
    );
    assert_eq!(
        redact("Playing: https://m.example/rest/stream?id=t1&u=alice&t=abc&s=salt"),
        "Playing: https://m.example/rest/stream?<hidden>"
    );
    assert_eq!(
        redact(r#"[ffmpeg] Opening 'https://a/x?apiKey=k' and "http://b/y?p=1", done"#),
        r#"[ffmpeg] Opening 'https://a/x?<hidden>' and "http://b/y?<hidden>", done"#
    );
    assert_eq!(
        redact("[ao/pipewire] requested format: 44100 Hz"),
        "[ao/pipewire] requested format: 44100 Hz"
    );
    assert_eq!(redact("file:///music/a.flac"), "file:///music/a.flac");
}

#[test]
fn commands_encode() {
    let mut ids = Ids::default();
    let mut vol = 50;
    let s = encode(
        &mut ids,
        &PlayerCmd::Load {
            media: Media {
                start: 12.5,
                ..media(7, "https://m/a")
            },
            next: Some(media(8, "https://m/b")),
            paused: false,
        },
        &mut vol,
    );
    let l: Vec<Value> = s
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(l[0]["command"], json!(["set_property", "pause", false]));
    assert_eq!(
        l[1]["command"],
        json!(["loadfile", "https://m/a", "replace", -1, "start=12.500"])
    );
    assert_eq!(
        l[2]["command"],
        json!(["loadfile", "https://m/b", "append", -1, ""])
    );
    assert_eq!(ids.loads.len(), 2);
    let s = encode(&mut ids, &PlayerCmd::Volume(30), &mut vol);
    assert_eq!(vol, 30);
    assert!(s.contains("\"volume\",30"), "{s}");
    let s = encode(&mut ids, &PlayerCmd::SetNext(None), &mut vol);
    assert_eq!(s, "{\"command\":[\"playlist-clear\"]}\n");
}

#[test]
fn events_decode_with_tokens() {
    let mut ids = Ids::default();
    let mut vol = 50;
    encode(&mut ids, &PlayerCmd::SetNext(Some(media(5, "u"))), &mut vol);
    // start-file before the loadfile reply.
    assert!(decode(&mut ids, r#"{"event":"start-file","playlist_entry_id":3}"#).is_empty());
    assert_eq!(
        decode(
            &mut ids,
            r#"{"request_id":1,"error":"success","data":{"playlist_entry_id":3}}"#
        ),
        vec![PlayerEvent::Started(5)]
    );
    assert_eq!(
        decode(&mut ids, r#"{"event":"start-file","playlist_entry_id":3}"#),
        vec![PlayerEvent::Started(5)]
    );
    assert_eq!(
        decode(
            &mut ids,
            r#"{"event":"end-file","reason":"error","playlist_entry_id":3}"#
        ),
        vec![PlayerEvent::Failed(5)]
    );
    assert!(
        decode(
            &mut ids,
            r#"{"event":"end-file","reason":"eof","playlist_entry_id":3}"#
        )
        .is_empty()
    );
    assert_eq!(
        decode(
            &mut ids,
            r#"{"event":"property-change","id":1,"name":"time-pos","data":1.5}"#
        ),
        vec![PlayerEvent::Position(1.5)]
    );
    assert_eq!(
        decode(
            &mut ids,
            r#"{"event":"property-change","id":4,"name":"idle-active","data":true}"#
        ),
        vec![PlayerEvent::Idle]
    );
    assert_eq!(
        decode(&mut ids, r#"{"event":"playback-restart"}"#),
        vec![PlayerEvent::Restarted]
    );
    assert_eq!(
        decode(
            &mut ids,
            r#"{"event":"property-change","id":2,"name":"pause","data":true}"#
        ),
        vec![PlayerEvent::Paused(true)]
    );
    encode(&mut ids, &PlayerCmd::SetNext(Some(media(6, "u"))), &mut vol);
    assert_eq!(
        decode(&mut ids, r#"{"request_id":2,"error":"loading failed"}"#),
        vec![PlayerEvent::Failed(6)]
    );
}

/// Gapless: the next track is appended with the load and
/// stays queued when a start asks for it again (its prefetch goes on);
/// once it plays, the one after is appended; nothing is replaced.
#[test]
fn next_stays_queued_and_is_never_replaced() {
    let mut ids = Ids::default();
    let mut vol = 50;
    let load = encode(
        &mut ids,
        &PlayerCmd::Load {
            media: media(1, "u1"),
            next: Some(media(2, "u2")),
            paused: false,
        },
        &mut vol,
    );
    assert!(load.contains(r#""u2","append""#), "{load}");
    // Track 1 starts; the engine asks for 2 next again (a new url salt).
    let again = encode(
        &mut ids,
        &PlayerCmd::SetNext(Some(media(2, "u2b"))),
        &mut vol,
    );
    assert_eq!(again, "", "already queued: not cleared");
    // mpv moves on to 2 by itself (gapless): then 3 is appended.
    decode(
        &mut ids,
        r#"{"request_id":2,"error":"success","data":{"playlist_entry_id":2}}"#,
    );
    assert_eq!(
        decode(&mut ids, r#"{"event":"start-file","playlist_entry_id":2}"#),
        vec![PlayerEvent::Started(2)]
    );
    let next = encode(
        &mut ids,
        &PlayerCmd::SetNext(Some(media(3, "u3"))),
        &mut vol,
    );
    assert!(next.contains("playlist-clear") && next.contains(r#""u3","append""#));
    assert!(!next.contains("replace"));
    // Changing the next (queue edit) replaces only the queued entry.
    let other = encode(
        &mut ids,
        &PlayerCmd::SetNext(Some(media(4, "u4"))),
        &mut vol,
    );
    assert!(other.contains("playlist-clear") && other.contains(r#""u4","append""#));
    let none = encode(&mut ids, &PlayerCmd::SetNext(None), &mut vol);
    assert!(none.contains("playlist-clear"));
    assert!(encode(&mut ids, &PlayerCmd::SetNext(None), &mut vol).contains("playlist-clear"));
}

#[test]
fn idle_from_before_a_load_is_ignored() {
    let mut ids = Ids::default();
    let mut vol = 50;
    let idle = r#"{"event":"property-change","id":4,"name":"idle-active","data":true}"#;
    encode(
        &mut ids,
        &PlayerCmd::Load {
            media: media(1, "u"),
            next: None,
            paused: false,
        },
        &mut vol,
    );
    assert!(decode(&mut ids, idle).is_empty());
    decode(
        &mut ids,
        r#"{"request_id":1,"error":"success","data":{"playlist_entry_id":1}}"#,
    );
    assert_eq!(
        decode(&mut ids, r#"{"event":"start-file","playlist_entry_id":1}"#),
        vec![PlayerEvent::Started(1)]
    );
    assert_eq!(decode(&mut ids, idle), vec![PlayerEvent::Idle]);
}
