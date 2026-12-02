//! Tests of the music app lists: genres, sorts within a genre, songs,
//! top artists.

use spectra_music_core::model::{MusicAlbum, MusicArtist, MusicTrack};

use super::*;
use crate::source::{Covered, StarKind, SyncAlbum, SyncTrack};

fn album(id: &str, artist: &str, genres: &[&str]) -> SyncAlbum {
    let mut a = SyncAlbum::plain(Covered::new(
        MusicAlbum {
            id: id.into(),
            name: format!("Album {id}"),
            artist: artist.into(),
            artist_id: Some(format!("ar-{artist}")),
            ..Default::default()
        },
        Some(format!("al-{id}")),
    ));
    a.genres = genres.iter().map(|g| g.to_string()).collect();
    a
}

fn artist(name: &str) -> Artist {
    Covered::new(
        MusicArtist {
            id: format!("ar-{name}"),
            name: name.into(),
            albums: 1,
            ..Default::default()
        },
        None,
    )
}

/// (id, title, created, played, play_count, starred_at)
type Row = (
    &'static str,
    &'static str,
    i64,
    Option<i64>,
    u64,
    Option<i64>,
);

fn tracks(album: &str, rows: &[Row]) -> Vec<SyncTrack> {
    rows.iter()
        .map(|(id, title, created, played, count, star)| SyncTrack {
            track: Covered::new(
                MusicTrack {
                    id: id.to_string(),
                    title: title.to_string(),
                    album_id: Some(album.into()),
                    starred: star.is_some(),
                    ..Default::default()
                },
                None,
            ),
            created: Some(*created),
            played: *played,
            play_count: (*count > 0).then_some(*count),
            starred_at: *star,
        })
        .collect()
}

fn lib() -> Library {
    let mut l = Library::memory();
    let a = vec![
        album("a1", "Ann", &["Rock", "Jazz"]),
        album("a2", "Bob", &["Jazz"]),
        album("a3", "Cy", &[]),
    ];
    let ar = vec![artist("Ann"), artist("Bob"), artist("Cy")];
    l.apply_catalog("", &a, &ar, &[], false).unwrap();
    l.put_album(
        &a[0].album,
        &tracks(
            "a1",
            &[
                ("t1", "Echo", 10, Some(50), 2, None),
                ("t2", "alpha", 30, None, 0, Some(5)),
            ],
        ),
    )
    .unwrap();
    l.put_album(
        &a[1].album,
        &tracks(
            "a2",
            &[
                ("t3", "Ébène", 20, Some(70), 5, Some(9)),
                ("t4", "delta", 40, Some(60), 1, None),
            ],
        ),
    )
    .unwrap();
    l.put_album(
        &a[2].album,
        &tracks("a3", &[("t5", "Zulu", 5, None, 0, None)]),
    )
    .unwrap();
    l
}

fn ids<T>(v: Vec<crate::source::Covered<T>>, id: fn(&T) -> &str) -> Vec<String> {
    v.iter().map(|x| id(&x.item).to_string()).collect()
}

fn song_ids(v: Vec<Track>) -> Vec<String> {
    ids(v, |t| &t.id)
}

#[test]
fn songs_by_every_sort() {
    let l = lib();
    let s = |sort| song_ids(l.songs(sort, 0, 10, 0));
    assert_eq!(s(AlbumSort::Newest), ["t4", "t2", "t3", "t1", "t5"]);
    assert_eq!(s(AlbumSort::Recent), ["t3", "t4", "t1"]);
    assert_eq!(s(AlbumSort::Frequent), ["t3", "t1", "t4"]);
    assert_eq!(s(AlbumSort::Starred), ["t3", "t2"]);
    assert_eq!(
        s(AlbumSort::Alpha),
        ["t2", "t4", "t3", "t1", "t5"],
        "case and accents ignored"
    );
    let r = s(AlbumSort::Random);
    assert_eq!(r.len(), 5);
    assert_eq!(r, song_ids(l.songs(AlbumSort::Random, 0, 10, 0)));
    // Pages.
    assert_eq!(song_ids(l.songs(AlbumSort::Newest, 1, 2, 0)), ["t2", "t3"]);
}

#[test]
fn songs_follow_local_plays_and_stars() {
    let mut l = lib();
    l.played("a3", Some("t5"), 100);
    assert_eq!(song_ids(l.songs(AlbumSort::Recent, 0, 1, 0)), ["t5"]);
    l.star("t1", StarKind::Track, true, 99);
    assert_eq!(
        song_ids(l.songs(AlbumSort::Starred, 0, 10, 0)),
        ["t1", "t3", "t2"]
    );
}

#[test]
fn albums_by_genre_any_sort() {
    let l = lib();
    let a = |sort, g| ids(l.albums_in(sort, g, 0, 10, 0), |x: &MusicAlbum| &x.id);
    assert_eq!(a(AlbumSort::Alpha, Some("Jazz")), ["a1", "a2"]);
    assert_eq!(a(AlbumSort::Alpha, Some("Rock")), ["a1"]);
    assert!(
        a(AlbumSort::Alpha, Some("rock")).is_empty(),
        "ids are exact"
    );
    assert!(a(AlbumSort::Starred, Some("Jazz")).is_empty());
    assert_eq!(a(AlbumSort::Random, Some("Jazz")).len(), 2);
    assert_eq!(a(AlbumSort::Alpha, None).len(), 3);
}

#[test]
fn top_artists_by_summed_plays() {
    let l = lib();
    let t = ids(l.top_artists(10), |x: &MusicArtist| &x.id);
    assert_eq!(t, ["ar-Bob", "ar-Ann"], "6 plays, 2 plays; Cy never");
    assert_eq!(l.top_artists(1).len(), 1);
}

#[test]
fn genres_stored_a_to_z() {
    let mut l = lib();
    let g = |n: &str, a, s| MusicGenre {
        id: n.into(),
        name: n.into(),
        albums: a,
        songs: s,
    };
    l.put_genres("", &[g("rock", 1, 2), g("Ambient", 0, 1), g("", 1, 1)])
        .unwrap();
    let got = l.genres();
    assert_eq!(got, [g("Ambient", 0, 1), g("rock", 1, 2)]);
    l.put_genres("", &[g("Jazz", 2, 4)]).unwrap();
    assert_eq!(l.genres(), [g("Jazz", 2, 4)], "replaced");
}
