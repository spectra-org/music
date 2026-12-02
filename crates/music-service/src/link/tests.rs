use super::*;

#[test]
fn socket_beside_spectra_socket_else_runtime() {
    assert_eq!(
        socket_path(Some("/tmp/x/s".into()), Some("/run/user/1".into())),
        Some(PathBuf::from("/tmp/x/s-player"))
    );
    assert_eq!(
        socket_path(None, Some("/run/user/1".into())),
        Some(PathBuf::from("/run/user/1/spectra-player.sock"))
    );
    assert_eq!(
        socket_path(Some("".into()), Some("/run/user/1".into())),
        Some(PathBuf::from("/run/user/1/spectra-player.sock"))
    );
    assert_eq!(socket_path(None, None), None);
}

#[test]
fn messages_round_trip_as_tagged_lines() {
    let a = WireAccount::new(
        "home",
        "https://m.invalid",
        &Creds::Token {
            user: "me".into(),
            password: "pw".into(),
        },
        Some(&Basic {
            user: "me".into(),
            password: "pp".into(),
        }),
        Some(320),
        None,
    );
    assert!(
        !format!(
            "{:?}",
            ToPlayer::Accounts {
                list: vec![a.clone()]
            }
        )
        .contains("pw")
    );
    assert_eq!(
        a.creds(),
        Creds::Token {
            user: "me".into(),
            password: "pw".into()
        }
    );
    assert_eq!(a.proxy().unwrap().password, "pp");
    for m in [
        ToPlayer::Hello { v: VERSION },
        ToPlayer::Accounts { list: vec![a] },
        ToPlayer::Hidden { on: true },
        ToPlayer::Act {
            id: 3,
            action: MusicActionReq {
                action: "seek".into(),
                position: Some(4.0),
                ..Default::default()
            },
        },
        ToPlayer::Play {
            id: 4,
            tracks: vec![WireTrack {
                track: MusicTrack {
                    id: "t1".into(),
                    ..Default::default()
                },
                cover: Some("al-1".into()),
            }],
            start: 0,
            shuffle: None,
        },
        ToPlayer::Quit { handover: true },
    ] {
        let l = line(&m);
        assert!(l.ends_with('\n') && !l[..l.len() - 1].contains('\n'));
        assert_eq!(serde_json::from_str::<ToPlayer>(&l).unwrap(), m);
    }
    assert_eq!(
        line(&ToPlayer::Hello { v: 1 }),
        "{\"t\":\"hello\",\"v\":1}\n"
    );
    assert_eq!(
        line(&ToPlayer::Quit { handover: false }),
        "{\"t\":\"quit\",\"handover\":false}\n"
    );
    for m in [
        FromPlayer::Hello {
            v: 1,
            pid: 9,
            build: "1-2".into(),
        },
        FromPlayer::State {
            player: Some(Box::default()),
            error: Some("crashed".into()),
            autoplay: Some(true),
        },
        FromPlayer::WantAuto {
            seeds: Vec::new(),
            exclude: vec!["t1".into()],
            after: Some("Artist".into()),
            count: 5,
        },
        FromPlayer::Done { id: 1, error: None },
        FromPlayer::WantCover {
            cover_id: "al-1".into(),
            item: "t1".into(),
        },
        FromPlayer::Raise,
        FromPlayer::Bye,
    ] {
        assert_eq!(serde_json::from_str::<FromPlayer>(&line(&m)).unwrap(), m);
    }
    // Another version's message is skipped, not an error for the link.
    assert!(serde_json::from_str::<ToPlayer>(r#"{"t":"dance"}"#).is_err());
}

/// Over a real socket pair: both directions, and the end is seen.
#[spectra_rt::test]
async fn pump_carries_lines_both_ways() {
    let (a, b) = UnixStream::pair().unwrap();
    let (tx, out) = mpsc::unbounded_channel::<ToPlayer>();
    let (inc, mut rx) = mpsc::unbounded_channel::<FromPlayer>();
    let task = spectra_rt::spawn(pump(a, out, inc));
    tx.send(ToPlayer::Hello { v: VERSION }).unwrap();
    let mut lines = BufReader::new(b.clone()).lines();
    assert_eq!(
        lines.next_line().await.unwrap().unwrap(),
        r#"{"t":"hello","v":2}"#
    );
    let mut w = b;
    w.write_all(b"{\"t\":\"dance\"}\n{\"t\":\"raise\"}\n")
        .await
        .unwrap();
    assert_eq!(rx.recv().await, Some(FromPlayer::Raise));
    drop(w);
    drop(lines);
    task.await.unwrap();
    assert_eq!(rx.recv().await, None);
}
