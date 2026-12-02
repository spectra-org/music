//! End to end (the real Audiobookshelf adapter on a fake
//! server): a book removed from continue listening and reset to not
//! started (both through ABS's routes, the store at once), a show's order
//! switched and kept, Play on a show, and the next episode queued while
//! one plays.

use spectra_music_core::model::MusicListReq;

use super::spoken::{ids, start_abs_on};
use super::*;
use crate::http::Method;

async fn continue_of(h: &mut H, media: &str) -> MusicResult {
    match h
        .ask(MusicRequest::List(MusicListReq {
            req: "c".into(),
            kind: "continue".into(),
            media: Some(media.into()),
            ..Default::default()
        }))
        .await
    {
        MusicReply::Result(r) => r,
        other => panic!("{other:?}"),
    }
}

fn act_on(name: &str, id: &str) -> MusicActionReq {
    MusicActionReq {
        id: Some(id.into()),
        ..action(name)
    }
}

fn book_progress(r: &MusicResult) -> Option<spectra_music_core::model::MediaProgress> {
    match &r.head {
        Some(MusicItem::Book(b)) => b.progress.clone(),
        other => panic!("{other:?}"),
    }
}

#[spectra_rt::test(paused)]
async fn a_book_removed_from_continue_listening_then_reset() {
    let (mut h, seen) = start_abs_on(crate::audiobookshelf::tests::server, vec![], vec![]);
    h.synced().await;
    assert_eq!(ids(&continue_of(&mut h, "audiobook").await), ["abs:b1"]);
    // The book's detail kept (later pages come from the store).
    h.list("book", Some("abs:b1")).await;
    h.act(act_on("continue_hide", "abs:b1")).await.unwrap();
    assert!(continue_of(&mut h, "audiobook").await.items.is_empty());
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert!(
        r.url.ends_with("/remove-from-continue-listening"),
        "{}",
        r.url
    );
    // The progress stays, marked.
    let p = book_progress(&h.list("book", Some("abs:b1")).await).unwrap();
    assert!(p.hidden && p.position == 12.5);

    h.act(act_on("progress_reset", "abs:b1")).await.unwrap();
    let r = seen.lock().unwrap().last().cloned().unwrap();
    assert_eq!(r.method, Method::Delete);
    assert!(r.url.ends_with("/api/me/progress/p-b1"), "{}", r.url);
    assert!(book_progress(&h.list("book", Some("abs:b1")).await).is_none());
    assert!(h.act(action("continue_hide")).await.is_err(), "no id");
}

#[spectra_rt::test(paused)]
async fn show_order_play_on_a_show_and_the_next_episode() {
    let (mut h, _) = start_abs_on(crate::audiobookshelf::tests::server, vec![], vec![]);
    h.synced().await;
    // The fake show is explicit: shown for this.
    h.act(MusicActionReq {
        mode: Some("show".into()),
        ..action("explicit")
    })
    .await
    .unwrap();
    let r = h.list("show", Some("abs:s1")).await;
    assert_eq!(ids(&r), ["abs:s1~e1", "abs:s1~e2"]);
    // The chip switches it (no mode: the other one), kept.
    h.act(act_on("podcast_order", "abs:s1")).await.unwrap();
    let r = h.list("show", Some("abs:s1")).await;
    assert_eq!(ids(&r), ["abs:s1~e2", "abs:s1~e1"]);
    let Some(MusicItem::Show(s)) = &r.head else {
        panic!("{r:?}")
    };
    assert_eq!(s.order.as_deref(), Some("newest"));
    assert!(h.dir.path().join("music/podcasts.json").is_file());
    assert!(
        h.act(MusicActionReq {
            mode: Some("sideways".into()),
            ..act_on("podcast_order", "abs:s1")
        })
        .await
        .is_err()
    );

    // Play on the show: e2 is finished, so e1 (the next after it).
    h.act(MusicActionReq {
        items: vec!["abs:s1".into()],
        ..action("play")
    })
    .await
    .unwrap();
    let q = h.list("queue", None).await;
    let Some(MusicEntry::Item(MusicItem::Track(t))) = q.items.first() else {
        panic!("{q:?}")
    };
    assert_eq!(t.id, "abs:s1~e1");

    // e2 plays with nothing after it: the show's next (newest first: e1).
    h.act(MusicActionReq {
        items: vec!["abs:s1~e2".into()],
        ..action("play")
    })
    .await
    .unwrap();
    h.info(|i| i.player.as_ref().is_some_and(|p| p.count == 2))
        .await;
    let q = h.list("queue", None).await;
    let q: Vec<&str> = q
        .items
        .iter()
        .map(|e| match e {
            MusicEntry::Item(MusicItem::Track(t)) => t.id.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(q, ["abs:s1~e2", "abs:s1~e1"]);
}
