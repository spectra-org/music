//! Autoplay and instant mixes over the bus: suggestions queued
//! behind the queue and played gapless, removed and rejected, turned off
//! and on, the config's value, the store's fallback, and a mix.

use super::*;

fn on() -> Config {
    let mut c = config(true);
    c.autoplay.enable = true;
    c
}

fn by(id: &str, artist: &str) -> Track {
    let mut t = track(id, &format!("al-{id}"), 180);
    t.item.artist = artist.into();
    t
}

fn entries(r: &MusicResult) -> Vec<(String, bool)> {
    r.items
        .iter()
        .map(|e| match e {
            MusicEntry::Item(MusicItem::Track(t)) => (t.id.clone(), t.auto),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn e(id: &str, auto: bool) -> (String, bool) {
    (format!("home:{id}"), auto)
}

async fn count(h: &mut H, n: usize) -> MusicInfo {
    h.info(|i| i.player.as_ref().is_some_and(|p| p.count == n))
        .await
}

#[spectra_rt::test]
async fn autoplay_queues_suggestions_and_plays_into_them() {
    let mut h = start_with(on(), MprisMode::Off);
    h.src.similar.lock().unwrap().insert(
        "s:t3".into(),
        ["x1:B", "x2:B", "x3:C", "x4:D", "x5:E", "x6:C"]
            .iter()
            .map(|s| {
                let (id, a) = s.split_once(':').unwrap();
                by(id, a)
            })
            .collect(),
    );
    h.ready().await;
    h.list("album", Some("a1")).await;
    h.act(MusicActionReq {
        items: vec!["t3".into()],
        ..action("play")
    })
    .await
    .unwrap();
    let i = count(&mut h, 6).await;
    assert!(i.autoplay.on && i.autoplay.enable);
    // No artist twice in a row ("Artist", then B C B D E).
    let q = h.list("queue", None).await;
    assert_eq!(
        entries(&q),
        [
            e("t3", false),
            e("x1", true),
            e("x3", true),
            e("x2", true),
            e("x4", true),
            e("x5", true)
        ]
    );
    // Gapless into the first suggestion.
    let c = h.cmds(2).await;
    let PlayerCmd::Load { media, .. } = &c[0] else {
        panic!("{c:?}")
    };
    let x1 = c
        .iter()
        .find_map(|x| match x {
            PlayerCmd::SetNext(Some(m)) if m.url.ends_with("id=x1") => Some(m.token),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{c:?}"));
    h.player.send(PlayerEvent::Started(media.token));
    h.player.send(PlayerEvent::Started(x1));
    h.info(|i| i.player.as_ref().is_some_and(|p| p.index == 1))
        .await;
    let q = h.list("queue", None).await;
    assert_eq!(entries(&q)[1], e("x1", false), "started: a plain entry");
    // Removed by hand: never suggested again; off: every suggestion goes.
    h.act(MusicActionReq {
        index: Some(2),
        ..action("queue_remove")
    })
    .await
    .unwrap();
    h.act(MusicActionReq {
        on: Some(false),
        ..action("autoplay")
    })
    .await
    .unwrap();
    let i = count(&mut h, 2).await;
    assert!(!i.autoplay.on);
    let saved = std::fs::read_to_string(h.dir.path().join("music/player.json")).unwrap();
    assert!(saved.contains("\"autoplay\":false"), "{saved}");
    assert!(
        saved.contains("\"played\":[\"home:t3\",\"home:x1\"]"),
        "{saved}"
    );
    h.act(MusicActionReq {
        on: Some(true),
        ..action("autoplay")
    })
    .await
    .unwrap();
    h.info(|i| i.player.as_ref().is_some_and(|p| p.count > 2))
        .await;
    let q = entries(&h.list("queue", None).await);
    assert!(!q.contains(&e("x3", true)), "{q:?}");
    assert!(q[2..].iter().all(|(_, auto)| *auto), "{q:?}");
    // Repeat on: suggestions go (the queue never runs out).
    h.act(MusicActionReq {
        mode: Some("all".into()),
        ..action("repeat")
    })
    .await
    .unwrap();
    count(&mut h, 2).await;
}

#[spectra_rt::test]
async fn without_similar_songs_the_store_carries_on() {
    let mut h = start_with(on(), MprisMode::Off);
    h.ready().await;
    h.synced().await;
    h.act(MusicActionReq {
        items: vec!["t1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    // The library's other tracks (one artist: taken anyway), one by one.
    count(&mut h, 3).await;
    let q = entries(&h.list("queue", None).await);
    assert_eq!(q[0], e("t1", false));
    assert!(q[1..].iter().all(|(_, auto)| *auto), "{q:?}");
    assert!(h.src.asked.lock().unwrap().contains(&"similar"));
}

#[spectra_rt::test]
async fn the_config_value_overrides_the_toggle_only_when_it_changes() {
    let mut h = start_with(on(), MprisMode::Off);
    h.ready().await;
    h.act(MusicActionReq {
        on: Some(false),
        ..action("autoplay")
    })
    .await
    .unwrap();
    h.info(|i| !i.autoplay.on).await;
    // Reloaded with the same value: the toggle stands.
    let mut h = h.restart(on()).await;
    let i = h.info(|i| i.status == "ok" && !i.autoplay.on).await;
    assert!(i.autoplay.enable);
    // Changed in the config: it applies.
    let mut h = h.restart(config(true)).await;
    h.info(|i| i.status == "ok" && !i.autoplay.enable).await;
    let mut h = h.restart(on()).await;
    h.info(|i| i.autoplay.on && i.autoplay.enable).await;
}

#[spectra_rt::test]
async fn a_mix_replaces_the_queue_and_plays() {
    let mut h = start_with(config(true), MprisMode::Off);
    h.src
        .similar
        .lock()
        .unwrap()
        .insert("s:a1".into(), vec![by("x1", "B"), by("x2", "C")]);
    h.ready().await;
    h.act(MusicActionReq {
        items: vec!["t1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    assert_eq!(
        h.act(MusicActionReq {
            id: Some("a1".into()),
            kind: Some("genre".into()),
            ..action("mix")
        })
        .await,
        Err("bad_request".into())
    );
    h.act(MusicActionReq {
        id: Some("a1".into()),
        kind: Some("album".into()),
        ..action("mix")
    })
    .await
    .unwrap();
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.count >= 3 && p.playing))
        .await;
    assert!(i.player.unwrap().track.album_id.as_deref() == Some("home:a1"));
    let q = entries(&h.list("queue", None).await);
    assert!(
        q.contains(&e("x1", false)) && q.contains(&e("x2", false)),
        "{q:?}"
    );
}
