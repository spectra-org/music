//! The accounts the library side hands over (all of them): the fleet
//! of providers built from them, and a handover that carries on once they
//! are in.

use super::*;

impl Engine {
    pub(super) fn set_accounts(&mut self, list: Vec<WireAccount>) {
        if self.accounts == list && self.source.is_some() {
            return;
        }
        let members: Vec<Arc<Scoped>> = list
            .iter()
            .map(|a| {
                let p: Arc<dyn crate::source::Provider> =
                    match self.deps.source.as_ref().and_then(|f| f.get(&a.name)) {
                        Some(p) => p,
                        None => self.provider_of(a),
                    };
                Arc::new(Scoped::new(&a.name, p))
            })
            .collect();
        let src = Arc::new(Fleet::new(members));
        let audio_rate = list.first().map_or(0, |a| a.audio_rate);
        self.source = Some(src);
        self.accounts = list;
        // New stream headers (a proxy password) or rate: mpv starts again
        // with them at the next load.
        if self.player.is_some()
            && !self.loaded
            && (self.headers_of(self.queue.index()), audio_rate) != self.player_setup
        {
            self.player = None;
        }
        if std::mem::take(&mut self.carry_on) {
            match self.preload {
                Some((p, at)) => {
                    let at = handover::position(p, at, self.now());
                    self.preloading = self.load_current(false, at).is_ok();
                    if !self.preloading {
                        self.end_preload();
                    }
                }
                None => {
                    let _ = self.set_playing(true);
                }
            }
        }
    }

    /// The headers mpv needs for entry `i`: its account's.
    pub(super) fn headers_of(&self, i: usize) -> Vec<String> {
        match (&self.source, self.queue.get(i)) {
            (Some(s), Some(e)) => s.headers_for(&e.track.item.id),
            (Some(s), None) => s.stream_headers(),
            _ => Vec::new(),
        }
    }
}

impl Engine {
    /// The provider of an account the library side handed over, by its kind.
    fn provider_of(&self, a: &WireAccount) -> Arc<dyn crate::source::Provider> {
        match (a.kind.as_str(), a.api_key.clone()) {
            ("audiobookshelf", Some(token)) => {
                let abs = crate::audiobookshelf::Abs::new(
                    &a.url,
                    token,
                    a.proxy(),
                    self.deps.transport.clone(),
                );
                // The library side's token, renewed for both.
                let abs = match a.tokens.0.clone() {
                    Some(t) => abs.with_tokens(t),
                    None => abs,
                };
                Arc::new(abs.named(&a.name))
            }
            _ => {
                let mut s = Subsonic::new(
                    &a.url,
                    a.creds(),
                    a.proxy(),
                    self.deps.transport.clone(),
                    self.deps.salt.clone(),
                )
                .named(&a.name);
                s.max_bit_rate = a.max_bit_rate;
                s.format = a.format.clone();
                Arc::new(s)
            }
        }
    }
}
