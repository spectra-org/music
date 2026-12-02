//! Queue actions over the bus.

use super::*;

#[spectra_rt::test]
async fn queue_actions() {
    let mut h = start(true);
    h.ready().await;
    // Ids the album reply showed: no further requests needed.
    h.list("album", Some("a1")).await;
    h.act(MusicActionReq {
        items: vec!["t1".into(), "t2".into()],
        ..action("play")
    })
    .await
    .unwrap();
    h.act(MusicActionReq {
        items: vec!["t3".into()],
        next: true,
        ..action("queue_add")
    })
    .await
    .unwrap();
    let ids = |r: &MusicResult| {
        r.items
            .iter()
            .map(|e| match e {
                MusicEntry::Item(MusicItem::Track(t)) => {
                    t.id.strip_prefix("home:").unwrap().to_string()
                }
                _ => panic!(),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&h.list("queue", None).await), ["t1", "t3", "t2"]);
    h.act(MusicActionReq {
        from: Some(2),
        to: Some(0),
        ..action("queue_move")
    })
    .await
    .unwrap();
    let q = h.list("queue", None).await;
    assert_eq!(
        (ids(&q), q.index),
        (vec!["t2".into(), "t1".into(), "t3".into()], Some(1))
    );
    h.act(MusicActionReq {
        index: Some(0),
        ..action("queue_remove")
    })
    .await
    .unwrap();
    h.act(MusicActionReq {
        index: Some(1),
        ..action("jump")
    })
    .await
    .unwrap();
    let q = h.list("queue", None).await;
    assert_eq!(
        (ids(&q), q.index),
        (vec!["t1".into(), "t3".into()], Some(1))
    );
    h.act(action("queue_clear")).await.unwrap();
    assert_eq!(ids(&h.list("queue", None).await), ["t3"]);
    assert_eq!(
        h.act(MusicActionReq {
            index: Some(9),
            ..action("jump")
        })
        .await,
        Err("bad_request".into())
    );
    h.act(MusicActionReq {
        mode: Some("all".into()),
        ..action("repeat")
    })
    .await
    .unwrap();
    h.act(MusicActionReq {
        value: Some(42.0),
        ..action("volume")
    })
    .await
    .unwrap();
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.volume == 42))
        .await;
    assert_eq!(i.player.unwrap().repeat, "all");
    let saved = std::fs::read_to_string(h.dir.path().join("music/player.json")).unwrap();
    assert!(
        saved.contains("\"volume\":42") && saved.contains("\"all\""),
        "{saved}"
    );
    h.act(MusicActionReq {
        id: Some("t3".into()),
        on: Some(true),
        ..action("star")
    })
    .await
    .unwrap();
    assert_eq!(
        h.src.stars.lock().unwrap()[0],
        ("t3".into(), StarKind::Track, true)
    );
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.track.starred))
        .await;
    assert!(i.player.unwrap().track.starred);
    assert_eq!(h.act(action("dance")).await, Err("bad_request".into()));
}
