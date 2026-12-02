//! Autoplay entries: suggestions queued at the end, marked `auto`
//! (`track.item.auto`), before they start. One that starts (or is jumped
//! past) becomes a plain entry; turning autoplay off removes the rest.

use super::*;

impl Queue {
    /// Entries after the current one.
    pub fn ahead(&self) -> usize {
        self.entries.len().saturating_sub(self.index + 1)
    }

    /// Where the suggestions start (the end when there are none).
    pub(super) fn auto_start(&self) -> usize {
        self.entries
            .iter()
            .position(|e| e.track.item.auto)
            .unwrap_or(self.entries.len())
    }

    pub fn add_auto(&mut self, tracks: Vec<Track>) {
        let new = self.entries_of(tracks);
        if new.is_empty() {
            return;
        }
        for mut e in new {
            e.track.item.auto = true;
            self.unshuffled.push(e.uid);
            self.entries.push(e);
        }
        self.changed();
    }

    /// The current entry and any suggestion before it are plain entries now.
    pub fn accept_current(&mut self) {
        let mut any = false;
        for e in self.entries.iter_mut().take(self.index + 1) {
            any |= std::mem::take(&mut e.track.item.auto);
        }
        if any {
            self.changed();
        }
    }

    /// Removes every suggestion not started yet; how many.
    pub fn remove_auto(&mut self) -> usize {
        self.remove_auto_where(|_| true)
    }

    /// Suggestions of tracks the user queues themselves go (no doubles).
    pub(super) fn remove_auto_of(&mut self, tracks: &[Track]) {
        let ids: std::collections::HashSet<&str> =
            tracks.iter().map(|t| t.item.id.as_str()).collect();
        self.remove_auto_where(|id| ids.contains(id));
    }

    fn remove_auto_where(&mut self, f: impl Fn(&str) -> bool) -> usize {
        let cur = self.current().map(|e| e.uid);
        let gone: Vec<u64> = self
            .entries
            .iter()
            .filter(|e| e.track.item.auto && Some(e.uid) != cur && f(&e.track.item.id))
            .map(|e| e.uid)
            .collect();
        if gone.is_empty() {
            return 0;
        }
        self.entries.retain(|e| !gone.contains(&e.uid));
        self.unshuffled.retain(|u| !gone.contains(u));
        self.index = cur.and_then(|c| self.position_of(c)).unwrap_or(0);
        self.changed();
        gone.len()
    }
}
