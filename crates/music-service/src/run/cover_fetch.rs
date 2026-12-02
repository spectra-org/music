//! Covers: which to fetch and when, the fetch jobs, and cover paths
//! filled into reply items.

use super::*;

impl Worker {
    /// Whether this cover is not to be fetched now: the server's image
    /// can't be shown (remembered on disk), or a fetch failed a moment ago.
    pub(super) fn skip_cover(&mut self, cover_id: &str) -> bool {
        if self.no_cover.contains(cover_id) {
            return true;
        }
        if covers::is_none(&self.covers_dir, cover_id) {
            self.no_cover.insert(cover_id.to_string());
            return true;
        }
        match self.cover_failed.get(cover_id) {
            Some(t) if t.elapsed() < COVER_RETRY => true,
            Some(_) => {
                self.cover_failed.remove(cover_id);
                false
            }
            None => false,
        }
    }

    /// Fetches a cover once: `item` (a reply's item) gets a `music_cover`
    /// when it is in; without one it is fetched ahead, after asked ones.
    pub(super) fn want_cover(&mut self, cover_id: &str, item: Option<&str>) {
        if self.skip_cover(cover_id) {
            return;
        }
        if let Some(item) = item {
            let waiting = self.cover_wait.entry(cover_id.to_string()).or_default();
            if !waiting.iter().any(|w| w == item) {
                waiting.push(item.to_string());
            }
        }
        if self.cover_busy.insert(cover_id.to_string()) {
            if item.is_some() {
                self.cover_queue.push_back(cover_id.to_string());
            } else {
                self.cover_prefetch.push_back(cover_id.to_string());
            }
        } else if item.is_some()
            && let Some(i) = self.cover_prefetch.iter().position(|c| c == cover_id)
        {
            // Asked for now: ahead of the prefetch.
            self.cover_prefetch.remove(i);
            self.cover_queue.push_back(cover_id.to_string());
        }
        self.pump_covers();
    }

    pub(super) fn pump_covers(&mut self) {
        let Some(src) = self.source.clone() else {
            return;
        };
        while self.cover_jobs < COVER_JOBS {
            let Some(cover_id) = self
                .cover_queue
                .pop_front()
                .or_else(|| self.cover_prefetch.pop_front())
            else {
                return;
            };
            self.cover_jobs += 1;
            let (tx, src, dir) = (self.tx.clone(), src.clone(), self.covers_dir.clone());
            spectra_rt::spawn(async move {
                let ok = match src.cover(&cover_id, covers::SIZE).await {
                    Ok(bytes) if !covers::usable(&bytes) => {
                        let (d, c) = (dir, cover_id.clone());
                        let _ = spectra_rt::spawn_blocking(move || covers::mark_none(&d, &c)).await;
                        Some(false)
                    }
                    Ok(bytes) => {
                        let c = cover_id.clone();
                        spectra_rt::spawn_blocking(move || covers::store(&dir, &c, &bytes))
                            .await
                            .is_ok_and(|r| r.is_ok())
                            .then_some(true)
                    }
                    Err(_) => None,
                };
                let _ = tx.send(Msg::Cover { cover_id, ok });
            });
        }
    }

    pub(super) fn on_cover(&mut self, bus: &Bus, cover_id: String, ok: Option<bool>) {
        self.cover_jobs = self.cover_jobs.saturating_sub(1);
        self.cover_busy.remove(&cover_id);
        let waiting = self.cover_wait.remove(&cover_id).unwrap_or_default();
        match ok {
            Some(false) => {
                self.no_cover.insert(cover_id.clone());
            }
            None => {
                self.cover_failed.insert(cover_id.clone(), Instant::now());
            }
            Some(true) => {}
        }
        if ok == Some(true)
            && let Some(path) = covers::cached(&self.covers_dir, &cover_id)
        {
            self.cover_touched.insert(cover_id.clone());
            for id in waiting {
                bus.publish(Event::MusicCover(Arc::new(MusicCover {
                    id,
                    cover_id: cover_id.clone(),
                    path: path.clone(),
                })));
            }
            if self.player_covers.remove(&cover_id) {
                self.send_player(ToPlayer::Cover { cover_id });
            }
        }
        self.pump_covers();
    }

    /// The cached file of a cover (marked used once per run), else `None`
    /// and a fetch for `item` started.
    pub(super) fn cover_path(&mut self, cover_id: &str, item: &str) -> Option<String> {
        let path = covers::cached(&self.covers_dir, cover_id);
        match &path {
            Some(p) => {
                if self.cover_touched.insert(cover_id.to_string()) {
                    covers::touch(std::path::Path::new(p));
                }
            }
            None => self.want_cover(cover_id, Some(item)),
        }
        path
    }

    /// Cover paths in, fetches started for the missing ones.
    pub(super) fn finish(&mut self, entries: Vec<Entry>) -> Vec<MusicItem> {
        entries
            .into_iter()
            .map(|(mut item, cover)| {
                if let Some(c) = cover {
                    let id = item.id().to_string();
                    let path = self.cover_path(&c, &id);
                    if let Some(slot) = item.cover_mut() {
                        *slot = path;
                    }
                }
                item
            })
            .collect()
    }
}
