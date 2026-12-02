//! One track's lyrics: from the cache while fresh, else the sources
//! in order. Only a lookup where every source answered is cached, so a
//! server that was down is asked again next time.

use std::sync::{Arc, Mutex};

use spectra_music_core::model::{MusicLyrics, MusicTrack};

use super::cache::{self, Entry};
use super::{Query, lrclib, pick};
use crate::http::Transport;
use crate::library::Library;
use crate::source::{Fleet, LyricsSource, MusicLibrary};

/// LRCLIB, when `[music.lyrics] online`.
#[derive(Clone)]
pub struct Online {
    pub transport: Transport,
    pub base: String,
}

pub struct Ctx {
    pub lib: Arc<Mutex<Library>>,
    /// The server, or why there is none now (a `state.music.error` kind).
    pub src: Result<Arc<Fleet>, &'static str>,
    pub online: Option<Online>,
    pub lang: Option<String>,
    pub now: u64,
}

/// What the sources said.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub lyrics: Option<MusicLyrics>,
    pub others: Vec<MusicLyrics>,
    /// A source failed (its kind): nothing is cached.
    pub error: Option<&'static str>,
}

/// The server, then LRCLIB.
pub async fn ask(ctx: &Ctx, q: &Query) -> Outcome {
    let mut out = Outcome::default();
    match &ctx.src {
        Ok(s) => match s.lyrics_for(q).await {
            Ok(all) => {
                let (best, others) = pick(all, ctx.lang.as_deref());
                out.others = others;
                if best.is_some() {
                    out.lyrics = best;
                    return out;
                }
            }
            Err(e) => out.error = Some(e.kind()),
        },
        Err(kind) => out.error = Some(kind),
    }
    if let Some(o) = &ctx.online {
        match lrclib::find(&o.transport, &o.base, q).await {
            Ok(l) => out.lyrics = l,
            Err(e) => out.error = out.error.or(Some(e.kind())),
        }
    }
    out
}

async fn blocking<T: Send + 'static>(
    lib: &Arc<Mutex<Library>>,
    f: impl FnOnce(&Library) -> T + Send + 'static,
) -> Option<T> {
    let lib = lib.clone();
    spectra_rt::spawn_blocking(move || f(&lib.lock().unwrap_or_else(|e| e.into_inner())))
        .await
        .ok()
}

/// Track `id`'s lyrics (`None`: there are none), or why not (a kind).
/// `known`: the track, when the caller has it (the playing one).
pub async fn lyrics(
    ctx: Ctx,
    id: String,
    known: Option<MusicTrack>,
) -> Result<Option<MusicLyrics>, &'static str> {
    let key = id.clone();
    let cached = blocking(&ctx.lib, move |l| cache::get(l.db(), &key))
        .await
        .and_then(|r| r.map_err(|e| eprintln!("music: lyrics cache: {e}")).ok())
        .flatten();
    let online = ctx.online.is_some();
    if let Some(c) = &cached
        && c.fresh(ctx.now, online)
    {
        return Ok(c.lyrics.clone());
    }
    let stale = cached.and_then(|c| c.lyrics);
    let track = match known {
        Some(t) => Some(t),
        None => {
            let key = id.clone();
            blocking(&ctx.lib, move |l| l.track(&key))
                .await
                .flatten()
                .map(|t| t.item)
        }
    };
    let track = match (track, &ctx.src) {
        (Some(t), _) => t,
        (None, Ok(s)) => match s.track(&id).await {
            Ok(t) => t.item,
            Err(e) => return stale.map(Some).ok_or(e.kind()),
        },
        (None, Err(kind)) => return stale.map(Some).ok_or(kind),
    };
    let out = ask(&ctx, &Query::from(&track)).await;
    if out.error.is_none() {
        let e = Entry {
            lyrics: out.lyrics.clone(),
            others: out.others,
            online,
            fetched_at: ctx.now,
        };
        if let Some(Err(err)) = blocking(&ctx.lib, move |l| cache::put(l.db(), &id, &e)).await {
            eprintln!("music: lyrics cache: {err}");
        }
    }
    match (out.lyrics, out.error) {
        (Some(l), _) => Ok(Some(l)),
        (None, Some(e)) => stale.map(Some).ok_or(e),
        (None, None) => Ok(None),
    }
}
