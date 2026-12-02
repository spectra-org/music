//! Autoplay and instant mixes from the worker's side: the player asks
//! for suggestions (`want_auto`) and gets them as `auto`; a `mix` action
//! becomes a `play` of the mix. Both run in a task: the similar source, the
//! store's fallbacks, then `pick` (crate::similar).

use super::*;
use crate::similar::{self, Ask, MixSeed, Rng, Seed, SimilarSource, SubsonicSimilar};

/// Suggestions asked for at once, at most.
const MAX_AUTO: usize = 20;

impl Worker {
    /// `[music.autoplay] source`: only `subsonic` is built (the config
    /// rejects the others), over the providers with the `similar` part.
    fn similar_source(&self) -> Option<Arc<dyn SimilarSource>> {
        let src = self.source.clone()?;
        if !src.members().iter().any(|m| m.similar().is_some()) {
            return None;
        }
        Some(Arc::new(SubsonicSimilar::new(src)))
    }

    /// The music library of every account, for the store's fallbacks.
    fn music_lib(&self) -> Option<Arc<Fleet>> {
        self.source.clone()
    }

    pub(super) fn on_want_auto(
        &mut self,
        seeds: Vec<WireTrack>,
        exclude: Vec<String>,
        after: Option<String>,
        count: usize,
    ) {
        let ask = Ask {
            seeds: seeds.into_iter().map(|w| Seed::Track(w.track)).collect(),
            exclude: exclude.into_iter().collect(),
            after,
            count: count.min(MAX_AUTO),
        };
        let (sim, src) = (self.similar_source(), self.music_lib());
        let (lib, tx) = (self.lib.clone(), self.tx.clone());
        spectra_rt::spawn(async move {
            let mut rng = Rng::seeded();
            let t = similar::suggest(
                sim.as_deref(),
                src.as_deref().map(|f| f as &dyn crate::similar::Catalog),
                &lib,
                &ask,
                &mut rng,
            )
            .await;
            let _ = tx.send(Msg::Suggested(t));
        });
    }

    /// Sent even when empty: the player asks again only after its queue
    /// changed.
    pub(super) fn on_suggested(&mut self, tracks: Vec<Track>) {
        self.remember(tracks.clone());
        let tracks = tracks.iter().map(WireTrack::of).collect();
        self.send_player(ToPlayer::Auto { tracks });
    }

    /// `mix`: `id` and `kind` (`track`, `album`, `artist`, `playlist`)
    /// seed it; the queue is replaced with it and plays.
    pub(super) fn mix(&mut self, bus: &Bus, id: u64, a: MusicActionReq) {
        let seed =
            a.id.clone()
                .and_then(|i| MixSeed::parse(a.kind.as_deref(), i));
        let Some(seed) = seed else {
            return self.done(bus, id, &a.req, Err("bad_request"));
        };
        self.kick();
        let (sim, src) = (self.similar_source(), self.music_lib());
        let (lib, tx) = (self.lib.clone(), self.tx.clone());
        spectra_rt::spawn(async move {
            let mut rng = Rng::seeded();
            let r = similar::mix(
                &seed,
                sim.as_deref(),
                src.as_deref().map(|f| f as &dyn crate::similar::Catalog),
                &lib,
                &mut rng,
            )
            .await
            .map_err(Fail::from);
            let a = MusicActionReq {
                action: "play".into(),
                start: Some(0),
                ..a
            };
            let _ = tx.send(Msg::Resolved { id, a, r });
        });
    }

    /// The config's part for the player, at connect.
    pub(super) fn autoplay_msg(&self) -> ToPlayer {
        ToPlayer::Autoplay {
            enable: self.cfg.autoplay.enable,
            history: self.cfg.autoplay.history,
        }
    }

    /// `[music.spoken]` for the player, at connect.
    pub(super) fn spoken_msg(&self) -> ToPlayer {
        ToPlayer::Spoken {
            smart_rewind: self.cfg.spoken.smart_rewind,
            rewind_max_s: self.cfg.spoken.rewind_max_s,
        }
    }
}
