//! Subsonic adapter tests: tokens, salts, error kinds, cover fallbacks,
//! encoding.

use super::raw::{RawAlbum, RawArtist, RawPlaylist};
use super::*;

#[test]
fn token_is_md5_of_password_and_salt() {
    // The example from the Subsonic API docs.
    assert_eq!(
        token("sesame", "c19b2d"),
        "26719a1196d2a940705a59634eb18eab"
    );
}

#[test]
fn salt_is_fresh() {
    let s = random_salt();
    let (a, b) = (s(), s());
    assert_eq!(a.len(), 24);
    assert_ne!(a, b);
}

#[test]
fn errors_map_to_kinds() {
    let r = |status: u16, body: &str| Response {
        status,
        content_type: None,
        body: body.as_bytes().to_vec(),
        ..Default::default()
    };
    let fail = |code: u32| {
        format!(
            r#"{{"subsonic-response":{{"status":"failed","error":{{"code":{code},"message":"leak me"}}}}}}"#
        )
    };
    assert_eq!(check(&r(200, &fail(40))), Err(SourceError::Auth));
    assert_eq!(check(&r(200, &fail(44))), Err(SourceError::Auth));
    assert_eq!(check(&r(200, &fail(70))), Err(SourceError::NotFound));
    assert_eq!(check(&r(200, &fail(0))), Err(SourceError::Server));
    assert_eq!(check(&r(401, &fail(40))), Err(SourceError::Auth));
    assert_eq!(
        check(&r(401, "<html>Authelia</html>")),
        Err(SourceError::ProxyAuth)
    );
    assert_eq!(check(&r(403, "")), Err(SourceError::ProxyAuth));
    assert_eq!(check(&r(302, "")), Err(SourceError::ProxyAuth));
    assert_eq!(check(&r(404, "")), Err(SourceError::NotFound));
    assert_eq!(check(&r(502, "")), Err(SourceError::Server));
    assert_eq!(check(&r(200, "<html>")), Err(SourceError::BadReply));
    assert_eq!(check(&r(200, "{}")), Err(SourceError::BadReply));
    assert!(check(&r(200, r#"{"subsonic-response":{"status":"ok"}}"#)).is_ok());
}

#[test]
fn covers_fall_back_to_the_item_id() {
    let album: RawAlbum = serde_json::from_str(
        r#"{"id":"al1","name":"N","song":[{"id":"s1","albumId":"al1"},{"id":"s2"},{"id":"s3","coverArt":"mf-s3"}]}"#,
    )
    .unwrap();
    let (a, tracks) = album.split();
    assert_eq!(a.cover.as_deref(), Some("al1"));
    let covers: Vec<_> = tracks.iter().map(|t| t.cover.as_deref()).collect();
    // An album's tracks show the album's cover, not one file per track
    // (Navidrome gives tracks with embedded art their own `mf-` ids).
    assert_eq!(covers, [Some("al1"), Some("al1"), Some("al1")]);
    let artist: RawArtist = serde_json::from_str(r#"{"id":"ar1","name":"A"}"#).unwrap();
    assert_eq!(artist.into_artist().cover.as_deref(), Some("ar1"));
    let pl: RawPlaylist = serde_json::from_str(r#"{"id":"pl1","name":"P","coverArt":""}"#).unwrap();
    assert_eq!(pl.into_playlist().cover.as_deref(), Some("pl1"));
    let kept: RawAlbum = serde_json::from_str(r#"{"id":"al2","coverArt":"al-al2_0"}"#).unwrap();
    assert_eq!(kept.into_album().cover.as_deref(), Some("al-al2_0"));
}

#[test]
fn encode_reserved() {
    assert_eq!(encode("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
}

/// getAlbum may list disc 2 first: the album's tracks come out by disc,
/// then track; tracks without a number keep the server's order.
#[test]
fn album_songs_by_disc_then_track() {
    let raw: RawAlbum = serde_json::from_str(
        r#"{"id":"a1","name":"N","songCount":6,"song":[
            {"id":"b1","discNumber":2,"track":1},
            {"id":"b2","discNumber":2,"track":2},
            {"id":"x","discNumber":1},
            {"id":"a2","discNumber":1,"track":2},
            {"id":"a1","discNumber":1,"track":1},
            {"id":"y","discNumber":1}]}"#,
    )
    .unwrap();
    let (_, tracks) = raw.split();
    let ids: Vec<&str> = tracks.iter().map(|t| t.item.id.as_str()).collect();
    assert_eq!(ids, ["a1", "a2", "x", "y", "b1", "b2"]);
}

#[test]
fn album_disc_titles() {
    let raw: RawAlbum = serde_json::from_str(
        r#"{"id":"a1","name":"N","discTitles":[
            {"disc":1,"title":"Harbour Side"},{"disc":2,"title":" "},{"disc":3,"title":"Open Water"}]}"#,
    )
    .unwrap();
    let (al, _) = raw.split();
    let d: Vec<(u32, &str)> = al
        .item
        .discs
        .iter()
        .map(|d| (d.disc, d.title.as_str()))
        .collect();
    assert_eq!(d, [(1, "Harbour Side"), (3, "Open Water")]);
}
