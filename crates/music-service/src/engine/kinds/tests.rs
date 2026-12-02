//! The kind rules against fakes: music keeps gapless, scrobbles and
//! autoplay; spoken kinds resume, speed, chapters, sleep and progress; one
//! kind in the queue at a time.

use std::sync::{Arc, Mutex};

use spectra_music_core::model::{MediaChapter, MediaKind, MediaProgress, MusicTrack};

use super::progress::{Reporter, newest, send, snapshot};
use super::rewind::Rewind;
use super::sleep::Sleep;
use super::switch::{Stash, kind_of, queue_kind};
use super::{Rules, speed_for};
use crate::queue::Queue;
use crate::source::{BoxFuture, Covered, Progress, Res, Track};

fn t(id: &str, media: MediaKind) -> Track {
    Covered::new(
        MusicTrack {
            id: id.into(),
            media,
            ..Default::default()
        },
        None,
    )
}

#[test]
fn music_rules_are_the_old_path() {
    let m = Rules::of(MediaKind::Music);
    assert!(m.gapless && m.scrobble && m.autoplay);
    assert!(!m.resume && !m.speed && !m.chapters && !m.sleep);
    assert_eq!(m.progress_every_ms, None);
}

#[test]
fn spoken_rules() {
    for k in [MediaKind::Podcast, MediaKind::Audiobook] {
        let r = Rules::of(k);
        assert!(!r.gapless && !r.scrobble && !r.autoplay, "{k:?}");
        assert!(r.resume && r.speed && r.chapters && r.sleep, "{k:?}");
        assert_eq!(r.progress_every_ms, Some(10_000));
    }
    assert_eq!(Rules::of(MediaKind::Podcast).skip, (15.0, 30.0));
    assert_eq!(speed_for(MediaKind::Audiobook, 5.0), 3.0);
    assert_eq!(speed_for(MediaKind::Audiobook, 0.1), 0.5);
    assert_eq!(speed_for(MediaKind::Podcast, 1.5), 1.5);
    assert_eq!(speed_for(MediaKind::Music, 1.5), 1.0);
    assert_eq!(speed_for(MediaKind::Podcast, f64::NAN), 1.0);
}

#[test]
fn sleep_timer() {
    let s = Sleep::after_minutes(1_000, 15);
    assert!(!s.due(1_000 + 14 * 60_000, 0.0));
    assert!(s.due(1_000 + 15 * 60_000, 0.0));
    let c = Sleep::ChapterEnd(300.0);
    assert!(!c.due(u64::MAX, 299.5) && c.due(0, 300.0));
}

#[test]
fn progress_every_ten_seconds_and_never_for_music() {
    let mut r = Reporter::default();
    assert!(!r.due(MediaKind::Music, true, 0));
    assert!(!Reporter::at_once(MediaKind::Music));
    assert!(r.due(MediaKind::Audiobook, true, 0));
    assert!(
        !r.due(MediaKind::Audiobook, false, 0),
        "paused: no periodic report"
    );
    r.sent(1_000);
    assert!(!r.due(MediaKind::Audiobook, true, 10_999));
    assert!(r.due(MediaKind::Audiobook, true, 11_000));
    assert!(Reporter::at_once(MediaKind::Podcast));
    let p = snapshot(99.5, 100.0, 5);
    assert!(p.finished && p.updated == 5);
    assert!(!snapshot(50.0, 100.0, 5).finished);
}

/// A fake provider's progress part: what was reported.
#[derive(Default)]
struct FakeProgress(Mutex<Vec<(String, MediaProgress)>>);

impl Progress for FakeProgress {
    fn progress_of<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Res<Option<MediaProgress>>> {
        Box::pin(async move {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find(|(i, _)| i == id)
                .map(|x| x.1.clone()))
        })
    }
    fn report<'a>(&'a self, id: &'a str, p: &'a MediaProgress) -> BoxFuture<'a, Res<()>> {
        Box::pin(async move {
            self.0.lock().unwrap().push((id.into(), p.clone()));
            Ok(())
        })
    }
}

#[spectra_rt::test]
async fn progress_goes_to_the_provider() {
    let f = Arc::new(FakeProgress::default());
    let p = snapshot(42.0, 600.0, 7);
    send(Some(f.as_ref()), "abs:b1", &p).await.unwrap();
    send(None, "abs:b1", &p).await.unwrap();
    assert_eq!(f.0.lock().unwrap().len(), 1);
    assert_eq!(f.progress_of("abs:b1").await.unwrap(), Some(p.clone()));
    let older = MediaProgress {
        updated: 3,
        ..p.clone()
    };
    assert_eq!(
        newest(Some(older.clone()), Some(p.clone())),
        Some(p.clone())
    );
    assert_eq!(newest(Some(p.clone()), Some(older.clone())), Some(p));
    assert_eq!(newest(None, Some(older.clone())), Some(older));
}

#[test]
fn one_kind_in_the_queue_music_comes_back() {
    let mut q = Queue::new(1);
    q.replace(
        vec![t("h:1", MediaKind::Music), t("h:2", MediaKind::Music)],
        1,
        None,
    );
    let mut s = Stash::default();
    assert!(
        !s.before(&q, 12.0, MediaKind::Music),
        "same kind: nothing kept"
    );
    let book = vec![t("abs:b1", MediaKind::Audiobook)];
    assert_eq!(kind_of(&book), Some(MediaKind::Audiobook));
    assert!(s.before(&q, 12.0, MediaKind::Audiobook));
    q.replace(book, 0, None);
    assert_eq!(queue_kind(&q), MediaKind::Audiobook);
    assert_eq!(
        s.take_back(MediaKind::Music),
        None,
        "music ending brings nothing"
    );
    let back = s.take_back(MediaKind::Audiobook).expect("the music queue");
    assert_eq!(back.index, 1);
    assert_eq!(back.position, 12.0);
    assert_eq!(back.queue.len(), 2);
    assert!(s.is_empty());
    let mixed = vec![t("h:1", MediaKind::Music), t("abs:e1", MediaKind::Podcast)];
    assert_eq!(kind_of(&mixed), None);
}

fn ch(start: f64, end: f64) -> MediaChapter {
    MediaChapter {
        title: String::new(),
        start,
        end,
    }
}

#[test]
fn smart_rewind_grows_with_the_pause() {
    let r = Rewind::default();
    assert!(r.on && r.max_s == 30.0);
    let s = |secs: u64| r.amount(secs * 1000);
    assert_eq!(s(0), 0.0);
    assert_eq!(s(3), 0.0, "a moment: nothing");
    assert!((0.0..=1.0).contains(&s(9)), "{}", s(9));
    assert_eq!(s(60), 5.0);
    assert_eq!(s(600), 10.0);
    assert_eq!(s(3600), 20.0);
    assert_eq!(s(6 * 3600), 30.0);
    assert_eq!(s(7 * 24 * 3600), 30.0, "capped");
    // Never shrinks as the pause grows.
    let mut last = 0.0;
    for secs in (0..30_000).step_by(7) {
        let a = s(secs);
        assert!(a >= last, "{secs}: {a} < {last}");
        last = a;
    }
    let small = Rewind {
        on: true,
        max_s: 8.0,
    };
    assert_eq!(small.amount(3_600_000), 8.0, "rewind_max_s caps it");
    let off = Rewind {
        on: false,
        max_s: 30.0,
    };
    assert_eq!(off.amount(3_600_000), 0.0);
}

#[test]
fn smart_rewind_stays_in_the_chapter() {
    let r = Rewind::default();
    let chapters = [ch(0.0, 100.0), ch(100.0, 400.0)];
    // An hour paused (20 s), well into chapter 2.
    assert_eq!(r.resume_at(300.0, 3_600_000, &chapters), Some(280.0));
    // 5 s into chapter 2: back to its start, never into chapter 1.
    assert_eq!(r.resume_at(105.0, 3_600_000, &chapters), Some(100.0));
    // No chapters: never below 0.
    assert_eq!(r.resume_at(4.0, 3_600_000, &[]), Some(0.0));
    // Nothing to rewind: no seek.
    assert_eq!(r.resume_at(300.0, 2_000, &chapters), None);
    assert_eq!(r.resume_at(100.0, 3_600_000, &chapters), None);
    assert_eq!(r.resume_at(0.0, 3_600_000, &[]), None);
}
