//! Suggestions: `pick`'s rules, the Subsonic adapter's order and
//! fallthrough, the store's fallbacks, and mixes.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use spectra_music_core::model::{MusicAlbum, MusicArtist, MusicTrack};

use super::*;
use crate::library::Library;
use crate::source::{
    Album, AlbumSort, Artist, Covered, MusicLibrary, Playlist, SearchResult, Similar, SourceError,
    SyncAlbum, SyncTrack,
};

fn t(id: &str, artist: &str) -> Track {
    Covered::new(
        MusicTrack {
            id: id.into(),
            artist: artist.into(),
            artist_id: Some(format!("ar-{artist}")),
            ..Default::default()
        },
        None,
    )
}

fn ids(v: &[Track]) -> Vec<&str> {
    v.iter().map(|t| t.item.id.as_str()).collect()
}

#[test]
fn pick_skips_excluded_doubles_and_repeats_an_artist_never_in_a_row() {
    let c = vec![
        t("a1", "A"),
        t("a2", "A"),
        t("b1", "B"),
        t("a1", "A"),
        t("c1", "C"),
        t("x", "X"),
    ];
    let x = HashSet::from(["x".to_string()]);
    assert_eq!(
        ids(&pick(c.clone(), &x, Some("A"), 10)),
        ["b1", "a1", "c1", "a2"]
    );
    assert_eq!(ids(&pick(c.clone(), &x, None, 2)), ["a1", "b1"]);
    // Only one artist left: one anyway (never a dead end), no more.
    let one = vec![t("a1", "A"), t("a2", "A")];
    assert_eq!(ids(&pick(one, &HashSet::new(), Some("A"), 5)), ["a1"]);
    assert!(pick(Vec::new(), &HashSet::new(), None, 5).is_empty());
}

/// A server with similar songs by call (`s:<id>`, `s2:<artist id>`,
/// `top:<name>`) and the calls made.
#[derive(Default)]
struct Fake {
    songs: HashMap<String, Vec<Track>>,
    calls: Mutex<Vec<String>>,
    offline: bool,
    random: Vec<Track>,
}

impl Fake {
    fn answer(&self, key: String) -> BoxFuture<'_, Res<Vec<Track>>> {
        self.calls.lock().unwrap().push(key.clone());
        let r = if self.offline {
            Err(SourceError::Network)
        } else {
            Ok(self.songs.get(&key).cloned().unwrap_or_default())
        };
        Box::pin(async move { r })
    }
}

fn nope<T>() -> BoxFuture<'static, Res<T>> {
    Box::pin(async { Err(SourceError::NotFound) })
}

impl MusicLibrary for Fake {
    fn albums(&self, _: AlbumSort, _: u32, _: u32) -> BoxFuture<'_, Res<Vec<Album>>> {
        nope()
    }
    fn artists(&self) -> BoxFuture<'_, Res<Vec<Artist>>> {
        nope()
    }
    fn artist<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Res<(Artist, Vec<Album>)>> {
        nope()
    }
    fn album<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Res<(Album, Vec<Track>)>> {
        nope()
    }
    fn playlists(&self) -> BoxFuture<'_, Res<Vec<Playlist>>> {
        nope()
    }
    fn playlist<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Res<(Playlist, Vec<Track>)>> {
        nope()
    }
    fn track<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Res<Track>> {
        nope()
    }
    fn search<'a>(&'a self, _: &'a str, _: u32) -> BoxFuture<'a, Res<SearchResult>> {
        nope()
    }
    fn songs(&self, _: AlbumSort, _: u32, _: u32) -> BoxFuture<'_, Res<Vec<Track>>> {
        let r = self.random.clone();
        Box::pin(async move { Ok(r) })
    }
}

impl Similar for Fake {
    fn similar_songs<'a>(&'a self, id: &'a str, _: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        self.answer(format!("s:{id}"))
    }
    fn similar_songs2<'a>(&'a self, id: &'a str, _: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        self.answer(format!("s2:{id}"))
    }
    fn top_songs<'a>(&'a self, name: &'a str, _: u32) -> BoxFuture<'a, Res<Vec<Track>>> {
        self.answer(format!("top:{name}"))
    }
}

#[spectra_rt::test]
async fn subsonic_adapter_tries_track_then_artist_then_top_songs() {
    let f = Arc::new(Fake {
        songs: HashMap::from([
            // Navidrome without agents: no similar songs by the track.
            ("s2:ar-A".into(), vec![t("b1", "B"), t("c1", "C")]),
            ("top:A".into(), vec![t("c1", "C"), t("a9", "A")]),
        ]),
        ..Default::default()
    });
    let sim = SubsonicSimilar::new(f.clone());
    let seed = Seed::Track(t("a1", "A").item);
    let got = sim.similar(&seed, 10).await.unwrap();
    assert_eq!(ids(&got), ["b1", "c1", "a9"]);
    assert_eq!(*f.calls.lock().unwrap(), ["s:a1", "s2:ar-A", "top:A"]);
    // Enough from the first: no more calls.
    f.calls.lock().unwrap().clear();
    let got = sim.similar(&seed, 2).await.unwrap();
    assert_eq!(ids(&got), ["b1", "c1"]);
    assert_eq!(f.calls.lock().unwrap().len(), 2);
    // An album asks by the album first; an artist by the artist.
    f.calls.lock().unwrap().clear();
    let album = Seed::Album {
        id: "al1".into(),
        artist_id: Some("ar-A".into()),
        artist: "A".into(),
    };
    sim.similar(&album, 10).await.unwrap();
    let artist = Seed::Artist {
        id: "ar-A".into(),
        name: "A".into(),
    };
    sim.similar(&artist, 10).await.unwrap();
    assert_eq!(
        *f.calls.lock().unwrap(),
        ["s:al1", "s2:ar-A", "top:A", "s2:ar-A", "top:A"]
    );
    // Offline: one try, an error (the store's fallbacks take over).
    let off = SubsonicSimilar::new(Arc::new(Fake {
        offline: true,
        ..Default::default()
    }));
    assert_eq!(off.similar(&seed, 5).await, Err(SourceError::Network));
}

/// Albums g1 (Rock, 1994: A), g2 (Rock: B), j1 (Jazz, 1997: C), z1 (Pop,
/// 2010: D), two tracks each.
fn store() -> Mutex<Library> {
    let mut l = Library::memory();
    let albums: Vec<SyncAlbum> = [
        ("g1", "A", "Rock", 1994),
        ("g2", "B", "Rock", 2001),
        ("j1", "C", "Jazz", 1997),
        ("z1", "D", "Pop", 2010),
    ]
    .iter()
    .map(|(id, artist, genre, year)| {
        let mut a = SyncAlbum::plain(Covered::new(
            MusicAlbum {
                id: id.to_string(),
                name: id.to_string(),
                artist: artist.to_string(),
                artist_id: Some(format!("ar-{artist}")),
                year: Some(*year),
                ..Default::default()
            },
            None,
        ));
        a.genres = vec![genre.to_string()];
        a
    })
    .collect();
    let artists: Vec<Artist> = ["A", "B", "C", "D"]
        .iter()
        .map(|n| {
            Covered::new(
                MusicArtist {
                    id: format!("ar-{n}"),
                    name: n.to_string(),
                    albums: 1,
                    ..Default::default()
                },
                None,
            )
        })
        .collect();
    l.apply_catalog("", &albums, &artists, &[], false).unwrap();
    for a in &albums {
        let tracks: Vec<SyncTrack> = (1..=2)
            .map(|n| {
                let mut tr = t(&format!("{}-{n}", a.album.item.id), &a.album.item.artist);
                tr.item.album_id = Some(a.album.item.id.clone());
                tr.item.year = a.album.item.year;
                SyncTrack::plain(tr)
            })
            .collect();
        l.put_album(&a.album, &tracks).unwrap();
    }
    Mutex::new(l)
}

fn seed_of(id: &str, artist: &str, album: &str, year: u32) -> Seed {
    let mut tr = t(id, artist).item;
    tr.album_id = Some(album.into());
    tr.year = Some(year);
    Seed::Track(tr)
}

#[spectra_rt::test]
async fn without_similar_songs_the_store_suggests_genre_then_decade_then_any() {
    let lib = store();
    let f = Fake::default();
    let sim = SubsonicSimilar::new(Arc::new(Fake::default()));
    let ask = Ask {
        seeds: vec![seed_of("g1-1", "A", "g1", 1994)],
        exclude: HashSet::from(["g1-1".to_string()]),
        after: Some("A".into()),
        count: 1,
    };
    let mut rng = Rng::new(7);
    let got = suggest(Some(&sim), Some(&f), &lib, &ask, &mut rng).await;
    // The other Rock artist first (A's own second track would repeat A).
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].item.artist, "B");
    // More than the genre holds: the decade (Jazz 1997) and then any.
    let ask = Ask { count: 6, ..ask };
    let got = suggest(Some(&sim), Some(&f), &lib, &ask, &mut rng).await;
    let artists: Vec<&str> = got.iter().map(|t| t.item.artist.as_str()).collect();
    assert_eq!(got.len(), 6, "{artists:?}");
    assert_eq!(artists[0], "B");
    assert!(
        artists.contains(&"C") && artists.contains(&"D"),
        "{artists:?}"
    );
    assert!(artists.windows(2).all(|w| w[0] != w[1]), "{artists:?}");
    assert!(!ids(&got).contains(&"g1-1"));
    // Before any sync: the server's random songs.
    let empty = Mutex::new(Library::memory());
    let f = Fake {
        random: vec![t("r1", "R")],
        ..Default::default()
    };
    let got = suggest(Some(&sim), Some(&f), &empty, &ask, &mut rng).await;
    assert_eq!(ids(&got), ["r1"]);
}

#[spectra_rt::test]
async fn similar_songs_come_first_in_turns_per_seed() {
    let lib = store();
    let f = Arc::new(Fake {
        songs: HashMap::from([
            ("s:n1".into(), vec![t("x1", "X"), t("x2", "Y")]),
            ("s:n2".into(), vec![t("y1", "Z")]),
        ]),
        ..Default::default()
    });
    let sim = SubsonicSimilar::new(f.clone());
    let ask = Ask {
        seeds: vec![
            seed_of("n1", "N", "none", 1980),
            seed_of("n2", "M", "none", 1980),
        ],
        count: 3,
        ..Default::default()
    };
    let got = suggest(Some(&sim), Some(f.as_ref()), &lib, &ask, &mut Rng::new(1)).await;
    assert_eq!(ids(&got), ["x1", "y1", "x2"]);
}

#[spectra_rt::test]
async fn a_mix_starts_with_the_seed_and_fills_up() {
    let lib = store();
    let f = Arc::new(Fake {
        songs: HashMap::from([("s:j1-2".into(), vec![t("x1", "X")])]),
        ..Default::default()
    });
    let sim = SubsonicSimilar::new(f.clone());
    let mut rng = Rng::new(3);
    let m = mix(
        &MixSeed::Track("j1-2".into()),
        Some(&sim),
        Some(f.as_ref()),
        &lib,
        &mut rng,
    )
    .await
    .unwrap();
    assert_eq!(ids(&m)[..2], ["j1-2", "x1"]);
    // Stored tracks fill it up, none twice.
    assert!(m.len() >= 6, "{:?}", ids(&m));
    let set: HashSet<&str> = ids(&m).into_iter().collect();
    assert_eq!(set.len(), m.len());
    // An album: one of its tracks first.
    let m = mix(
        &MixSeed::Album("g2".into()),
        Some(&sim),
        Some(f.as_ref()),
        &lib,
        &mut rng,
    )
    .await
    .unwrap();
    assert!(m[0].item.id.starts_with("g2-"), "{:?}", ids(&m));
    assert!(f.calls.lock().unwrap().iter().any(|c| c == "s:g2"));
    // Unknown: not found.
    let e = mix(
        &MixSeed::Album("nope".into()),
        Some(&sim),
        Some(f.as_ref()),
        &lib,
        &mut rng,
    )
    .await;
    assert_eq!(e.err(), Some(SourceError::NotFound));
    assert_eq!(MixSeed::parse(Some("genre"), "x".into()), None);
    assert_eq!(
        MixSeed::parse(None, "t".into()),
        Some(MixSeed::Track("t".into()))
    );
}
