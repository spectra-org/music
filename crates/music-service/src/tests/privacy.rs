//! Privacy: sharing hides the track.

use super::*;

#[spectra_rt::test]
async fn sharing_hides_the_track() {
    let mut h = start(true);
    h.ready().await;
    h.list("album", Some("a1")).await;
    h.act(MusicActionReq {
        items: vec!["t1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    h.info(|i| {
        i.player
            .as_ref()
            .is_some_and(|p| p.track.title == "Title t1")
    })
    .await;
    h.bus.publish(Event::Sharing(true));
    let i = h.info(|i| i.hidden).await;
    let t = i.player.unwrap().track;
    assert_eq!(
        (
            t.title.as_str(),
            t.artist.as_str(),
            t.album.as_str(),
            t.cover
        ),
        ("", "", "", None)
    );
    assert_eq!(t.id, "home:t1");
    h.bus.publish(Event::Sharing(false));
    let i = h.info(|i| !i.hidden).await;
    assert_eq!(i.player.unwrap().track.title, "Title t1");
    // "shown" keeps it.
    let mut cfg = config(true);
    cfg.modes.sharing = crate::config::Privacy::Shown;
    let mut h = start_with(cfg, MprisMode::Off);
    h.ready().await;
    h.list("album", Some("a1")).await;
    h.act(MusicActionReq {
        items: vec!["t1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    h.bus.publish(Event::Sharing(true));
    h.act(MusicActionReq {
        value: Some(5.0),
        ..action("volume")
    })
    .await
    .unwrap();
    let i = h
        .info(|i| i.player.as_ref().is_some_and(|p| p.volume == 5))
        .await;
    assert!(!i.hidden);
    assert_eq!(i.player.unwrap().track.title, "Title t1");
}
