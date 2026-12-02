//! MPRIS over a p2p D-Bus connection: control and privacy.

use std::collections::HashMap;

use zbus::connection;
use zbus::proxy;

use super::*;

#[proxy(
    interface = "org.mpris.MediaPlayer2.Player",
    default_path = "/org/mpris/MediaPlayer2"
)]
trait Player {
    fn play_pause(&self) -> zbus::Result<()>;
    fn next(&self) -> zbus::Result<()>;
    #[zbus(property)]
    fn playback_status(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn metadata(&self) -> zbus::Result<HashMap<String, zbus::OwnedVariant>>;
    #[zbus(property)]
    fn set_volume(&self, v: f64) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.mpris.MediaPlayer2",
    default_path = "/org/mpris/MediaPlayer2"
)]
trait Root {
    fn raise(&self) -> zbus::Result<()>;
    #[zbus(property)]
    fn identity(&self) -> zbus::Result<String>;
}

async fn status(p: &PlayerProxy<'_>, want: &str) {
    timeout(WAIT, async {
        while p.playback_status().await.ok().as_deref() != Some(want) {
            spectra_rt::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("never {want}"));
}

#[spectra_rt::test]
async fn control_and_privacy() {
    let (a, b) = std::os::unix::net::UnixStream::pair().unwrap();
    let guid = zbus::Guid::generate();
    let (server, client) = spectra_rt::future::try_zip(
        connection::Builder::unix_stream(a)
            .server(guid)
            .p2p()
            .build(),
        connection::Builder::unix_stream(b).p2p().build(),
    )
    .await
    .unwrap();
    let mut h = start_with(config(true), MprisMode::Connection(server));
    h.ready().await;
    let p = PlayerProxy::builder(&client)
        .destination("org.mpris.MediaPlayer2.spectra")
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .unwrap();
    let root = RootProxy::builder(&client)
        .destination("org.mpris.MediaPlayer2.spectra")
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .unwrap();
    assert_eq!(root.identity().await.unwrap(), "Spectra");
    status(&p, "Stopped").await;
    h.list("album", Some("a1")).await;
    h.act(MusicActionReq {
        items: vec!["t1".into(), "t2".into()],
        ..action("play")
    })
    .await
    .unwrap();
    status(&p, "Playing").await;
    let m = p.metadata().await.unwrap();
    let title: String = m["xesam:title"].clone().try_into().unwrap();
    assert_eq!(title, "Title t1");
    assert!(m.contains_key("mpris:trackid") && m.contains_key("mpris:length"));
    p.play_pause().await.unwrap();
    status(&p, "Paused").await;
    h.cmds(2).await;
    p.next().await.unwrap();
    let c = h.cmds(1).await;
    assert!(
        matches!(c.last(), Some(PlayerCmd::Load { media, paused: true, .. }) if media.url.ends_with("id=t2")),
        "{c:?}"
    );
    p.set_volume(0.5).await.unwrap();
    h.info(|i| i.player.as_ref().is_some_and(|p| p.volume == 50))
        .await;
    h.bus.publish(Event::Sharing(true));
    h.info(|i| i.hidden).await;
    timeout(WAIT, async {
        while p.metadata().await.unwrap().contains_key("xesam:title") {
            spectra_rt::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("title stays while sharing");
    let m = p.metadata().await.unwrap();
    assert!(!m.contains_key("xesam:artist") && !m.contains_key("mpris:artUrl"));
    root.raise().await.unwrap();
    timeout(WAIT, async {
        loop {
            if let Ok(Event::MusicRaise) = h.rx.recv().await {
                return;
            }
        }
    })
    .await
    .expect("no raise");
}
