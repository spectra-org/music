//! Lyrics: `music_list` kind `lyrics`, the playing track's lookup
//! ahead, and the replies once a lookup ends.

use super::*;

impl Worker {
    pub(super) fn lyrics_reply(
        &self,
        bus: &Bus,
        id: u64,
        req: String,
        r: Result<Option<MusicLyrics>, &str>,
    ) {
        let offset = self.lyrics.cfg.offset_ms;
        let r = match r {
            Ok(l) => MusicResult {
                req,
                ok: true,
                kind: "lyrics".into(),
                // Hidden since the lookup started: nothing shows.
                lyrics: l
                    .filter(|_| !self.hidden())
                    .map(|l| lyrics::shifted(l, offset)),
                ..Default::default()
            },
            Err(e) => MusicResult {
                req,
                kind: "lyrics".into(),
                error: Some(e.into()),
                ..Default::default()
            },
        };
        self.reply(bus, id, MusicReply::Result(r));
    }

    pub(super) fn on_lyrics(&mut self, bus: &Bus, id: u64, req: MusicListReq) {
        let Some(track) = req.id.clone().filter(|i| !i.is_empty() && i.len() <= 256) else {
            return self.list_error(bus, id, &req, "bad_request");
        };
        // Off, sharing, or a book or an episode (never sent to
        // LRCLIB): none, and nothing is fetched.
        if !self.lyrics.cfg.enable || self.hidden() || self.is_spoken(&track) {
            return self.lyrics_reply(bus, id, req.req, Ok(None));
        }
        self.kick();
        if self.lyrics.want(&track, Some((id, req.req))) {
            self.fetch_lyrics(track);
        }
    }

    /// The playing track's lyrics are looked up as it starts.
    pub(super) fn prefetch_lyrics(&mut self) {
        let playing = self
            .player
            .as_ref()
            .filter(|p| p.track.media.is_music())
            .map(|p| p.track.id.clone());
        if !self.lyrics.playing(playing.as_deref()) || !self.lyrics.cfg.enable || self.hidden() {
            return;
        }
        if let Some(track) = playing
            && self.lyrics.want(&track, None)
        {
            self.fetch_lyrics(track);
        }
    }

    pub(super) fn fetch_lyrics(&mut self, track: String) {
        let known = match &self.player {
            Some(p) if p.track.id == track => Some(p.track.clone()),
            _ => self.tracks.get(&track).map(|t| t.item.clone()),
        };
        let ctx = fetch::Ctx {
            lib: self.lib.clone(),
            src: self.source.clone().ok_or(self.unavailable()),
            online: self.lyrics.online.clone(),
            lang: self.lyrics.lang.clone(),
            now: self.now(),
        };
        let tx = self.tx.clone();
        spectra_rt::spawn(async move {
            let r = fetch::lyrics(ctx, track.clone(), known).await;
            let _ = tx.send(Msg::Lyrics { track, r });
        });
    }

    pub(super) fn on_lyrics_done(
        &mut self,
        bus: &Bus,
        track: &str,
        r: Result<Option<MusicLyrics>, &'static str>,
    ) {
        for (id, req) in self.lyrics.done(track) {
            self.lyrics_reply(bus, id, req, r.clone());
        }
    }
}
