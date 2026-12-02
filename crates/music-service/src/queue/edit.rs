//! Queue edits: add (at the end or next), remove, move, clear, and
//! turning shuffle on or off.

use super::*;

impl Queue {
    /// Appends, or with `next` inserts right after the current one.
    pub fn add(&mut self, tracks: Vec<Track>, next: bool) {
        self.remove_auto_of(&tracks);
        let new = self.entries_of(tracks);
        if new.is_empty() {
            return;
        }
        let uids: Vec<u64> = new.iter().map(|e| e.uid).collect();
        if next && !self.entries.is_empty() {
            let at = self.index + 1;
            self.entries.splice(at..at, new);
            let cur = self.entries[self.index].uid;
            let u = self
                .unshuffled
                .iter()
                .position(|x| *x == cur)
                .map_or(self.unshuffled.len(), |p| p + 1);
            self.unshuffled.splice(u..u, uids);
        } else {
            // Before autoplay's suggestions.
            let at = self.auto_start();
            let before = self.entries.get(at).map(|e| e.uid);
            self.entries.splice(at..at, new);
            let u = before
                .and_then(|b| self.unshuffled.iter().position(|x| *x == b))
                .unwrap_or(self.unshuffled.len());
            self.unshuffled.splice(u..u, uids);
        }
        self.changed();
    }

    /// Removes entry `i`; true if it was the current one (the following one
    /// is current now, or the last when it was the last).
    pub fn remove(&mut self, i: usize) -> Option<bool> {
        if i >= self.entries.len() {
            return None;
        }
        let e = self.entries.remove(i);
        self.unshuffled.retain(|u| *u != e.uid);
        let was = i == self.index;
        if i < self.index {
            self.index -= 1;
        }
        if self.index >= self.entries.len() {
            self.index = self.entries.len().saturating_sub(1);
        }
        self.changed();
        Some(was)
    }

    pub fn move_entry(&mut self, from: usize, to: usize) -> bool {
        let n = self.entries.len();
        if from >= n || to >= n {
            return false;
        }
        if from == to {
            return true;
        }
        let cur = self.entries[self.index].uid;
        let e = self.entries.remove(from);
        self.entries.insert(to, e);
        if !self.shuffle {
            self.unshuffled = self.entries.iter().map(|e| e.uid).collect();
        }
        self.index = self.position_of(cur).unwrap_or(0);
        self.changed();
        true
    }

    /// Everything but the current one.
    pub fn clear(&mut self) {
        match self.entries.get(self.index).cloned() {
            Some(cur) => {
                self.unshuffled = vec![cur.uid];
                self.entries = vec![cur];
            }
            None => {
                self.entries.clear();
                self.unshuffled.clear();
            }
        }
        self.index = 0;
        self.changed();
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if self.entries.is_empty() {
            self.changed();
            return;
        }
        let cur = self.entries[self.index].uid;
        if on {
            self.unshuffled = self.entries.iter().map(|e| e.uid).collect();
            let e = self.entries.remove(self.index);
            self.entries.insert(0, e);
            self.index = 0;
            self.shuffle_from(0);
        } else {
            let order = std::mem::take(&mut self.unshuffled);
            let mut rest = std::mem::take(&mut self.entries);
            for uid in &order {
                if let Some(p) = rest.iter().position(|e| e.uid == *uid) {
                    self.entries.push(rest.remove(p));
                }
            }
            self.entries.extend(rest);
            self.unshuffled = self.entries.iter().map(|e| e.uid).collect();
            self.index = self.position_of(cur).unwrap_or(0);
        }
        self.changed();
    }
}
