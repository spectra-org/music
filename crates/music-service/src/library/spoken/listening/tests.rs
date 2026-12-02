//! Podcast order per show, continue listening per show, the next episode,
//! and items removed from continue listening.

use spectra_music_core::config::PodcastOrder;
use spectra_music_core::model::{Audiobook, MediaProgress, PodcastEpisode, PodcastShow};

use super::super::super::Library;
use super::*;

fn ep(id: &str, show: &str, published: u64) -> PodcastEpisode {
    PodcastEpisode {
        id: id.into(),
        account: "abs".into(),
        show_id: show.into(),
        show: "Show".into(),
        title: id.into(),
        published: Some(published),
        duration: 100,
        ..Default::default()
    }
}

fn show(id: &str) -> PodcastShow {
    PodcastShow {
        id: id.into(),
        account: "abs".into(),
        title: id.into(),
        ..Default::default()
    }
}

fn prog(pos: f64, fin: bool, at: u64) -> MediaProgress {
    MediaProgress {
        position: pos,
        duration: 100.0,
        finished: fin,
        updated: at,
        ..Default::default()
    }
}

fn ids(v: &[PodcastEpisode]) -> Vec<&str> {
    v.iter().map(|e| e.id.as_str()).collect()
}

/// Show `a` with episodes 1-4 (published in that order), show `b` with 1-2.
fn two_shows() -> Library {
    let mut l = Library::memory();
    let a: Vec<PodcastEpisode> = (1..=4)
        .map(|i| ep(&format!("abs:a~{i}"), "abs:a", i))
        .collect();
    let b: Vec<PodcastEpisode> = (1..=2)
        .map(|i| ep(&format!("abs:b~{i}"), "abs:b", i))
        .collect();
    l.put_shows("abs", &[(show("abs:a"), a), (show("abs:b"), b)])
        .unwrap();
    l
}

#[test]
fn next_up_is_in_progress_else_after_the_last_finished() {
    let e = |id: &str, p: Option<MediaProgress>| PodcastEpisode {
        progress: p,
        ..ep(id, "s", 0)
    };
    let v = vec![
        e("1", Some(prog(100.0, true, 1))),
        e("2", None),
        e("3", Some(prog(100.0, true, 2))),
        e("4", None),
    ];
    assert_eq!(
        next_up(&v).unwrap().id,
        "4",
        "after the last finished, not 2"
    );
    let mut w = v.clone();
    w[1].progress = Some(prog(10.0, false, 3));
    assert_eq!(next_up(&w).unwrap().id, "2", "in progress wins");
    assert!(next_up(&v[..3]).is_none(), "through: none");
    assert!(next_up(&[e("1", None)]).is_none(), "never started: none");
    assert_eq!(after(&v, "1").unwrap().id, "2");
    assert_eq!(after(&v, "2").unwrap().id, "4", "finished ones skipped");
    assert!(after(&v, "4").is_none());
}

#[test]
fn order_per_show_and_continue_one_entry_per_show() {
    let mut l = two_shows();
    l.put_progress(
        "abs",
        &[
            ("abs:a~1".into(), prog(100.0, true, 10)),
            ("abs:a~2".into(), prog(100.0, true, 20)),
            ("abs:b~1".into(), prog(30.0, false, 30)),
        ],
    )
    .unwrap();
    // Oldest first: a continues with 3 (not the newest, 4); b with its
    // episode in progress; last listened first.
    assert_eq!(ids(&l.continue_episodes(10)), ["abs:b~1", "abs:a~3"]);
    assert_eq!(l.show_target("abs:a").unwrap().id, "abs:a~3");
    assert_eq!(l.episode_after("abs:a~3").unwrap().id, "abs:a~4");
    assert_eq!(
        ids(&l.show("abs:a").unwrap().1),
        ["abs:a~1", "abs:a~2", "abs:a~3", "abs:a~4"]
    );
    // Show a newest first: its list turns; the next after the last
    // finished (2) in that order is 1, which is finished: none.
    let mut o = Orders::default();
    o.shows.insert("abs:a".into(), PodcastOrder::Newest);
    l.set_orders(o);
    let (s, e) = l.show("abs:a").unwrap();
    assert_eq!(s.order.as_deref(), Some("newest"));
    assert_eq!(ids(&e), ["abs:a~4", "abs:a~3", "abs:a~2", "abs:a~1"]);
    assert_eq!(ids(&l.continue_episodes(10)), ["abs:b~1"]);
    assert_eq!(
        l.show_target("abs:a").unwrap().id,
        "abs:a~4",
        "first unfinished"
    );
    // The config's default applies to shows without their own.
    l.set_orders(Orders {
        default: PodcastOrder::Newest,
        ..Default::default()
    });
    assert_eq!(ids(&l.show("abs:b").unwrap().1), ["abs:b~2", "abs:b~1"]);
}

#[test]
fn finishing_moves_the_entry_on() {
    let mut l = two_shows();
    l.set_progress("abs:a~1", &prog(50.0, false, 10)).unwrap();
    assert_eq!(ids(&l.continue_episodes(10)), ["abs:a~1"]);
    l.set_progress("abs:a~1", &prog(100.0, true, 11)).unwrap();
    assert_eq!(ids(&l.continue_episodes(10)), ["abs:a~2"]);
}

#[test]
fn removed_until_listened_again() {
    let mut l = two_shows();
    l.put_books(
        "abs",
        &[Audiobook {
            id: "abs:k".into(),
            account: "abs".into(),
            duration: 100,
            ..Default::default()
        }],
    )
    .unwrap();
    l.set_progress("abs:k", &prog(10.0, false, 10)).unwrap();
    l.set_progress("abs:a~2", &prog(10.0, false, 10)).unwrap();
    assert_eq!(l.continue_books(10).len(), 1);
    l.hide_continue("abs:k", 20).unwrap();
    l.hide_continue("abs:a", 20).unwrap();
    assert!(l.continue_books(10).is_empty());
    assert!(l.continue_episodes(10).is_empty());
    // The progress stays (and says so).
    let p = l.progress_of("abs:k").unwrap();
    assert!(p.hidden && p.position == 10.0);
    // Listened to again: back.
    l.set_progress("abs:k", &prog(12.0, false, 30)).unwrap();
    l.set_progress("abs:a~2", &prog(12.0, false, 30)).unwrap();
    assert_eq!(l.continue_books(10).len(), 1);
    assert_eq!(ids(&l.continue_episodes(10)), ["abs:a~2"]);
    // The provider's flag (a sync) hides it too.
    l.put_progress(
        "abs",
        &[(
            "abs:k".into(),
            MediaProgress {
                hidden: true,
                ..prog(12.0, false, 40)
            },
        )],
    )
    .unwrap();
    assert!(l.continue_books(10).is_empty());
    // Not started: the progress and the hide gone.
    l.reset_progress("abs:k").unwrap();
    assert!(l.progress_of("abs:k").is_none());
    assert!(l.book("abs:k").unwrap().progress.is_none());
}
