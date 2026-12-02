//! What the player publishes: its state to the daemon and the MPRIS view
//! (no track text or cover while hidden).

use super::*;

impl Engine {
    /// The track for the state; the daemon hides it while sharing (it knows
    /// first), so it is never out of step.
    pub(super) fn track_info(&self, t: &Track) -> MusicTrack {
        let mut m = t.item.clone();
        m.cover = t
            .cover
            .as_deref()
            .and_then(|c| covers::cached(&self.covers_dir, c));
        m
    }

    pub(super) fn info(&self) -> Option<MusicPlayerInfo> {
        self.queue.current().map(|e| MusicPlayerInfo {
            // A paused preload shows as the playing it carries on.
            playing: (self.loaded && self.playing)
                || self.preload.is_some()
                || self.spoken.opening.is_some_and(|o| o.1),
            position: self.anchor.0,
            position_at: self.anchor.1,
            duration: if self.duration > 0.0 {
                self.duration
            } else {
                e.track.item.duration as f64
            },
            volume: self.volume,
            shuffle: self.queue.shuffle(),
            repeat: self.queue.repeat.as_str().into(),
            queue_rev: self.queue.rev(),
            index: self.queue.index(),
            count: self.queue.len(),
            track: self.track_info(&e.track),
        })
    }

    pub(super) fn mpris_view(&mut self) -> mpris::View {
        let hidden = self.hidden;
        let mut art = None;
        let mut meta = match self.queue.current() {
            None => mpris::Meta::default(),
            Some(e) => {
                let t = &e.track;
                if !hidden && let Some(c) = &t.cover {
                    art = Some((c.clone(), t.item.id.clone()));
                }
                let length = if self.duration > 0.0 {
                    self.duration
                } else {
                    t.item.duration as f64
                };
                mpris::Meta {
                    uid: Some(e.uid),
                    length_us: (length * 1e6) as i64,
                    title: (!hidden).then(|| t.item.title.clone()),
                    artist: (!hidden).then(|| t.item.artist.clone()),
                    album: (!hidden).then(|| t.item.album.clone()),
                    art_url: None,
                    track_number: if hidden { None } else { t.item.track },
                }
            }
        };
        if let Some((cover, item)) = art {
            match covers::cached(&self.covers_dir, &cover) {
                Some(p) => meta.art_url = Some(format!("file://{p}")),
                None if self.asked_cover.as_deref() != Some(cover.as_str())
                    && self.daemon.is_some() =>
                {
                    // The daemon fetches it (and pushes it to the shell).
                    self.to_daemon(FromPlayer::WantCover {
                        cover_id: cover.clone(),
                        item,
                    });
                    self.asked_cover = Some(cover);
                }
                None => {}
            }
        }
        mpris::View {
            status: match (self.loaded, self.playing) {
                (true, true) => "Playing",
                (true, false) => "Paused",
                _ => "Stopped",
            },
            loop_status: match self.queue.repeat {
                Repeat::Off => "None",
                Repeat::One => "Track",
                Repeat::All => "Playlist",
            },
            shuffle: self.queue.shuffle(),
            volume: self.volume as f64 / 100.0,
            position_us: (self.position_now() * 1e6) as i64,
            can_next: self.queue.next_index(false).is_some(),
            can_prev: !self.queue.is_empty(),
            can_play: !self.queue.is_empty(),
            meta,
        }
    }

    pub(super) async fn publish(&mut self) {
        let now = (
            self.info(),
            self.player_error.map(|f| f.as_str().to_string()),
            self.auto.on,
        );
        if self.daemon.is_some() && self.last_sent.as_ref() != Some(&now) {
            self.to_daemon(FromPlayer::State {
                player: now.0.clone().map(Box::new),
                error: now.1.clone(),
                autoplay: Some(now.2),
            });
            self.last_sent = Some(now);
        }
        let view = self.mpris_view();
        let seeked = self.seeked.take();
        if let Some(m) = &mut self.mpris {
            m.update(view).await;
            if let Some(p) = seeked {
                m.seeked(p).await;
            }
        }
    }
}
