//! The `subsonic` adapter: the server's own similar songs. A track:
//! `getSimilarSongs` by the track (sonic similarity with AudioMuse), then
//! `getSimilarSongs2` by its artist, then the artist's `getTopSongs`; an
//! album: by the album, then its artist; an artist: by the artist, then its
//! top songs. Each step only adds; a failing one is passed over.

use std::collections::HashSet;
use std::sync::Arc;

use spectra_rt::BoxFuture;

use super::{Seed, SimilarSource};
use crate::source::{Res, Similar, SourceError, Track};

pub struct SubsonicSimilar {
    src: Arc<dyn Similar>,
}

impl SubsonicSimilar {
    pub fn new(src: Arc<dyn Similar>) -> Self {
        Self { src }
    }
}

enum Step<'a> {
    Similar(&'a str),
    Similar2(&'a str),
    Top(&'a str),
}

fn steps(seed: &Seed) -> Vec<Step<'_>> {
    let mut s = Vec::new();
    match seed {
        Seed::Track(t) => {
            s.push(Step::Similar(&t.id));
            if let Some(a) = &t.artist_id {
                s.push(Step::Similar2(a));
            }
            if !t.artist.is_empty() {
                s.push(Step::Top(&t.artist));
            }
        }
        Seed::Album {
            id,
            artist_id,
            artist,
        } => {
            s.push(Step::Similar(id));
            if let Some(a) = artist_id {
                s.push(Step::Similar2(a));
            }
            if !artist.is_empty() {
                s.push(Step::Top(artist));
            }
        }
        Seed::Artist { id, name } => {
            s.push(Step::Similar2(id));
            if !name.is_empty() {
                s.push(Step::Top(name));
            }
        }
    }
    s
}

impl SimilarSource for SubsonicSimilar {
    fn similar<'a>(&'a self, seed: &'a Seed, count: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        Box::pin(async move {
            let mut out: Vec<Track> = Vec::new();
            let mut seen = HashSet::new();
            let mut offline: Option<SourceError> = None;
            for step in steps(seed) {
                if out.len() >= count as usize {
                    break;
                }
                let got = match step {
                    Step::Similar(id) => self.src.similar_songs(id, count).await,
                    Step::Similar2(id) => self.src.similar_songs2(id, count).await,
                    Step::Top(name) => self.src.top_songs(name, count).await,
                };
                match got {
                    Ok(ts) => {
                        for t in ts {
                            if seen.insert(t.item.id.clone()) {
                                out.push(t);
                            }
                        }
                    }
                    // Not there at all: the rest would fail the same way.
                    Err(e) if e.offline() => {
                        offline = Some(e);
                        break;
                    }
                    Err(_) => {}
                }
            }
            match offline {
                Some(e) if out.is_empty() => Err(e),
                _ => {
                    out.truncate(count as usize);
                    Ok(out)
                }
            }
        })
    }
}
