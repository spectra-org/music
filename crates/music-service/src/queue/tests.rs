use spectra_music_core::model::MusicTrack;

use super::*;
use crate::source::Covered;

fn t(id: &str) -> Track {
    Covered::new(
        MusicTrack {
            id: id.into(),
            ..Default::default()
        },
        None,
    )
}

fn ids(q: &Queue) -> Vec<String> {
    q.entries()
        .iter()
        .map(|e| e.track.item.id.clone())
        .collect()
}

fn cur(q: &Queue) -> &str {
    &q.current().unwrap().track.item.id
}

fn q5() -> Queue {
    let mut q = Queue::new(7);
    q.replace(["a", "b", "c", "d", "e"].map(t).to_vec(), 1, Some(false));
    q
}

#[test]
fn replace_and_jump() {
    let mut q = q5();
    assert_eq!(cur(&q), "b");
    let r = q.rev();
    assert!(q.set_index(4));
    assert_eq!(cur(&q), "e");
    assert!(q.rev() > r);
    assert!(!q.set_index(5));
    q.replace(vec![t("x")], 9, None);
    assert_eq!((q.index(), cur(&q)), (0, "x"));
}

#[test]
fn repeat_modes() {
    let mut q = q5();
    q.set_index(4);
    assert_eq!(q.next_index(true), None);
    assert_eq!(q.next_index(false), None);
    q.repeat = Repeat::All;
    assert_eq!(q.next_index(true), Some(0));
    q.repeat = Repeat::One;
    assert_eq!(q.next_index(true), Some(4));
    assert_eq!(q.next_index(false), Some(0), "a skip leaves repeat one");
    q.set_index(2);
    assert_eq!(q.next_index(false), Some(3));
    q.set_index(0);
    q.repeat = Repeat::Off;
    assert_eq!(q.prev_index(), None);
    q.repeat = Repeat::All;
    assert_eq!(q.prev_index(), Some(4));
    q.set_index(3);
    assert_eq!(q.prev_index(), Some(2));
}

#[test]
fn play_next_and_add() {
    let mut q = q5();
    q.add(vec![t("n1"), t("n2")], true);
    assert_eq!(ids(&q), ["a", "b", "n1", "n2", "c", "d", "e"]);
    q.add(vec![t("z")], false);
    assert_eq!(ids(&q).last().unwrap(), "z");
    assert_eq!(cur(&q), "b");
    let mut empty = Queue::new(1);
    empty.add(vec![t("x")], true);
    assert_eq!(ids(&empty), ["x"]);
}

#[test]
fn remove_keeps_the_current_one() {
    let mut q = q5();
    assert_eq!(q.remove(0), Some(false));
    assert_eq!((cur(&q), q.index()), ("b", 0));
    assert_eq!(q.remove(0), Some(true));
    assert_eq!(cur(&q), "c", "the following one is current");
    q.set_index(2);
    assert_eq!(q.remove(2), Some(true));
    assert_eq!(cur(&q), "d", "the last one removed: the new last");
    assert_eq!(q.remove(9), None);
}

#[test]
fn move_follows_the_current_one() {
    let mut q = q5();
    assert!(q.move_entry(1, 4));
    assert_eq!(ids(&q), ["a", "c", "d", "e", "b"]);
    assert_eq!((cur(&q), q.index()), ("b", 4));
    assert!(q.move_entry(0, 2));
    assert_eq!(ids(&q), ["c", "d", "a", "e", "b"]);
    assert_eq!(q.index(), 4);
    assert!(!q.move_entry(0, 5));
}

#[test]
fn clear_keeps_the_current_one() {
    let mut q = q5();
    q.clear();
    assert_eq!(ids(&q), ["b"]);
    assert_eq!(q.index(), 0);
}

#[test]
fn shuffle_and_back() {
    let mut q = q5();
    q.set_shuffle(true);
    assert_eq!(cur(&q), "b");
    assert_eq!(q.index(), 0, "the current one first");
    let mut s = ids(&q);
    s.sort();
    assert_eq!(s, ["a", "b", "c", "d", "e"]);
    q.add(vec![t("n")], true);
    assert_eq!(ids(&q)[1], "n");
    q.set_index(3);
    let now = cur(&q).to_string();
    q.set_shuffle(false);
    assert_eq!(ids(&q), ["a", "b", "n", "c", "d", "e"]);
    assert_eq!(cur(&q), now);
}

#[test]
fn shuffled_replace_starts_with_start() {
    let mut q = Queue::new(3);
    q.replace(["a", "b", "c", "d"].map(t).to_vec(), 2, Some(true));
    assert_eq!((q.index(), cur(&q)), (0, "c"));
    assert!(q.shuffle());
    q.set_shuffle(false);
    assert_eq!(ids(&q), ["a", "b", "c", "d"]);
    assert_eq!(cur(&q), "c");
}

fn autos(q: &Queue) -> Vec<bool> {
    q.entries().iter().map(|e| e.track.item.auto).collect()
}

#[test]
fn autoplay_entries_stay_behind_the_queue() {
    // Suggestions go to the end, marked; what the user adds goes
    // before them; one that starts is a plain entry; off removes the rest.
    let mut q = q5();
    q.set_index(4);
    q.add_auto(vec![t("x"), t("y")]);
    assert_eq!(ids(&q), ["a", "b", "c", "d", "e", "x", "y"]);
    assert_eq!(autos(&q), [false, false, false, false, false, true, true]);
    assert_eq!(q.ahead(), 2);
    q.add(vec![t("u")], false);
    assert_eq!(ids(&q), ["a", "b", "c", "d", "e", "u", "x", "y"]);
    q.add(vec![t("n")], true);
    assert_eq!(ids(&q)[5..], ["n", "u", "x", "y"]);
    let r = q.rev();
    q.set_index(8);
    q.accept_current();
    assert!(q.rev() > r);
    // Jumping past suggestions takes those on the way too.
    assert_eq!(autos(&q), [false; 9]);
    q.add_auto(vec![t("z")]);
    q.set_index(6);
    q.add_auto(vec![t("w")]);
    assert_eq!(q.remove_auto(), 2);
    assert_eq!(ids(&q), ["a", "b", "c", "d", "e", "n", "u", "x", "y"]);
    assert_eq!(cur(&q), "u");
    assert_eq!(q.remove_auto(), 0);
}

#[test]
fn autoplay_entries_survive_shuffle_order() {
    // Shuffle off again restores the order with suggestions at the end.
    let mut q = q5();
    q.add_auto(vec![t("x")]);
    q.add(vec![t("u")], false);
    q.set_shuffle(true);
    q.set_shuffle(false);
    assert_eq!(ids(&q), ["a", "b", "c", "d", "e", "u", "x"]);
}
