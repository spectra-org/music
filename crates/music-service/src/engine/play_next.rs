//! Play next episode: while a podcast
//! episode plays with nothing queued after it, the library side is asked
//! once for its show's next episode (in the show's order, `[music.podcasts]
//! play_next`) and it is queued as a plain entry, so playback carries on
//! when this one ends. Asked once per entry: removing it is respected.

use spectra_music_core::model::MediaKind;

use super::*;

impl Engine {
    /// Each loop round.
    pub(super) fn want_next(&mut self) {
        let Some((uid, id, kind)) = self.current_spoken() else {
            return;
        };
        if kind != MediaKind::Podcast
            || self.daemon.is_none()
            || self.queue.repeat != Repeat::Off
            || self.queue.ahead() > 0
            || self.spoken.next_asked == Some(uid)
        {
            return;
        }
        self.spoken.next_asked = Some(uid);
        self.to_daemon(FromPlayer::WantNext { after: id });
    }

    pub(super) fn on_next_episode(&mut self, after: String, track: Option<WireTrack>) {
        let Some(t) = track else {
            return;
        };
        let still = self
            .queue
            .current()
            .is_some_and(|e| e.track.item.id == after);
        let queued = self
            .queue
            .entries()
            .iter()
            .any(|e| e.track.item.id == t.track.id);
        if !still || queued || self.queue.ahead() > 0 {
            return;
        }
        self.queue.add(vec![t.into_track()], false);
        self.after_queue_change();
    }
}
