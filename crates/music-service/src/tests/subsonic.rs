//! The Subsonic adapter over a fake transport: auth, proxy headers, parsing,
//! error mapping, the library listing.

use super::*;

#[spectra_rt::test]
async fn subsonic_token_auth_and_proxy_header() {
    let (t, seen) = fake_transport(|_| {
        json(
            r#"{"subsonic-response":{"status":"ok","version":"1.16.1","serverVersion":"0.55.2","openSubsonic":true}}"#,
        )
    });
    let c = client(
        "proxy_auth = \"basic\"\nproxy_username = \"alice\"\n",
        store(&[
            ("music/home", "sesame"),
            ("music/home/proxy", "fake-authelia"),
        ]),
        t,
    )
    .await
    .unwrap();
    let info = c.ping().await.unwrap();
    assert_eq!(info.version.as_deref(), Some("0.55.2"));
    let req = seen.lock().unwrap()[0].clone();
    assert_eq!(
        req.url,
        "https://music.example.invalid/rest/ping?u=me&t=26719a1196d2a940705a59634eb18eab&s=c19b2d&v=1.16.1&c=spectra&f=json"
    );
    let b = req.basic.unwrap();
    assert_eq!(
        (b.user.as_str(), b.password.as_str()),
        ("alice", "fake-authelia")
    );
    assert_eq!(
        c.stream_headers(),
        vec![format!("Authorization: {}", b.header())]
    );
    assert!(
        c.stream_url("t 1").contains("/rest/stream?u=me&t=")
            && c.stream_url("t 1").ends_with("&id=t%201")
    );
}

#[spectra_rt::test]
async fn subsonic_api_key_and_same_proxy_password() {
    let (t, seen) = fake_transport(|_| json(r#"{"subsonic-response":{"status":"ok"}}"#));
    let d = tempfile::tempdir().unwrap();
    let k = d.path().join("key");
    std::fs::write(&k, "fake-key\n").unwrap();
    let c = client(
        &format!("api_key_file = {:?}\n", k.display().to_string()),
        FakeStore::default(),
        t,
    )
    .await
    .unwrap();
    c.ping().await.unwrap();
    let url = seen.lock().unwrap()[0].url.clone();
    assert!(
        url.contains("?apiKey=fake-key&v=") && !url.contains("u=me"),
        "{url}"
    );
    let (t, seen) = fake_transport(|_| json(r#"{"subsonic-response":{"status":"ok"}}"#));
    let c = client(
        "proxy_auth = \"basic\"\nproxy_same = true\n",
        store(&[("music/home", "pw")]),
        t,
    )
    .await
    .unwrap();
    c.ping().await.unwrap();
    let b = seen.lock().unwrap()[0].basic.clone().unwrap();
    assert_eq!((b.user.as_str(), b.password.as_str()), ("me", "pw"));
    let e = client(
        "proxy_auth = \"basic\"\n",
        store(&[("music/home", "pw")]),
        no_net(),
    )
    .await
    .err()
    .unwrap();
    assert_eq!(e.kind(), "no_password", "the proxy password is missing");
}

#[spectra_rt::test]
async fn subsonic_parses_and_maps_errors() {
    let (t, seen) = fake_transport(|req| {
        if req.url.contains("/rest/getAlbum?") {
            json(
                r#"{"subsonic-response":{"status":"ok","album":{"id":"a1","name":"N","artist":"A","artistId":"ar","songCount":2,"duration":300,"year":1999,"coverArt":"al-a1","starred":"2024-01-01T00:00:00Z","song":[{"id":"s1","title":"One","artist":"A","album":"N","albumId":"a1","track":1,"discNumber":1,"duration":150,"coverArt":"al-a1"},{"id":"s2","title":"Two","duration":150}]}}}"#,
            )
        } else if req.url.contains("/rest/getAlbumList2?") {
            json(
                r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[{"id":"a1","name":"N","songCount":2}]}}}"#,
            )
        } else if req.url.contains("/rest/getCoverArt?") {
            Response {
                status: 200,
                content_type: Some("image/jpeg".into()),
                body: b"img".to_vec(),
                ..Default::default()
            }
        } else if req.url.contains("/rest/getArtists?") {
            Response {
                status: 401,
                content_type: Some("text/html".into()),
                body: b"<html>Authelia</html>".to_vec(),
                ..Default::default()
            }
        } else {
            json(
                r#"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}}"#,
            )
        }
    });
    let c = client("", store(&[("music/home", "pw")]), t).await.unwrap();
    let (al, songs) = c.album("a1").await.unwrap();
    assert!(al.item.starred && al.item.year == Some(1999) && al.cover.as_deref() == Some("al-a1"));
    assert_eq!(songs.len(), 2);
    assert_eq!(
        (songs[0].item.track, songs[0].item.disc, songs[1].item.track),
        (Some(1), Some(1), None)
    );
    let list = c.albums(AlbumSort::Alpha, 40, 20).await.unwrap();
    assert_eq!(list.len(), 1);
    assert!(
        seen.lock()
            .unwrap()
            .last()
            .unwrap()
            .url
            .ends_with("&type=alphabeticalByName&size=20&offset=40")
    );
    assert_eq!(c.cover("al-a1", 600).await.unwrap(), b"img");
    assert_eq!(c.artists().await.unwrap_err(), SourceError::ProxyAuth);
    assert_eq!(c.ping().await.unwrap_err(), SourceError::Auth);
    c.star("a1", StarKind::Album, true).await.unwrap_err();
    assert!(
        seen.lock()
            .unwrap()
            .last()
            .unwrap()
            .url
            .contains("/rest/star?")
            && seen
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .url
                .ends_with("&albumId=a1")
    );
    c.scrobble("s1", 5, true).await.unwrap_err();
    assert!(
        seen.lock()
            .unwrap()
            .last()
            .unwrap()
            .url
            .ends_with("&id=s1&time=5&submission=true")
    );
}

#[spectra_rt::test]
async fn subsonic_library_listing_with_dates() {
    let (t, seen) = fake_transport(|req| {
        if req.url.contains("/rest/getAlbumList2?") {
            json(
                r#"{"subsonic-response":{"status":"ok","albumList2":{"album":[{"id":"a1","name":"N","songCount":2,"coverArt":"al-a1_65f","created":"2024-05-01T10:20:30.5Z","played":"1970-01-01T00:00:01Z","playCount":3,"starred":"1970-01-02"}]}}}"#,
            )
        } else if req.url.contains("/rest/getPlaylists?") {
            json(
                r#"{"subsonic-response":{"status":"ok","playlists":{"playlist":[{"id":"p1","name":"Mix","changed":"2024-01-01T00:00:00Z"}]}}}"#,
            )
        } else if req.url.contains("/rest/getScanStatus?") {
            json(
                r#"{"subsonic-response":{"status":"ok","scanStatus":{"scanning":false,"count":9,"lastScan":"2024-06-01T00:00:00Z"}}}"#,
            )
        } else if req.url.contains("/rest/getStarred2?") {
            json(
                r#"{"subsonic-response":{"status":"ok","starred2":{"song":[{"id":"s9"}],"album":[{"id":"a1"}]}}}"#,
            )
        } else if req.url.contains("/rest/search3?") {
            json(
                r#"{"subsonic-response":{"status":"ok","searchResult3":{"song":[{"id":"s1","albumId":"a1","title":"One","playCount":2,"created":"1970-01-01T00:00:02Z"}]}}}"#,
            )
        } else {
            json(r#"{"subsonic-response":{"status":"failed","error":{"code":0}}}"#)
        }
    });
    let c = client("", store(&[("music/home", "pw")]), t).await.unwrap();
    let a = c.library_albums(500, 500).await.unwrap();
    assert!(
        seen.lock()
            .unwrap()
            .last()
            .unwrap()
            .url
            .ends_with("&type=alphabeticalByName&size=500&offset=500")
    );
    assert_eq!(
        (a[0].created, a[0].played, a[0].starred_at),
        (Some(1_714_558_830_500), Some(1000), Some(86_400_000))
    );
    assert_eq!(a[0].album.item.play_count, Some(3));
    assert_eq!(a[0].album.cover.as_deref(), Some("al-a1_65f"));
    let p = c.library_playlists().await.unwrap();
    assert_eq!(p[0].changed.as_deref(), Some("2024-01-01T00:00:00Z"));
    assert_eq!(
        c.scan_status().await.unwrap().as_deref(),
        Some("2024-06-01T00:00:00Z")
    );
    assert_eq!(c.starred_tracks().await.unwrap(), Some(vec!["s9".into()]));
    // Every track in pages: search3 with an empty query.
    let t = c.library_tracks(1000, 500).await.unwrap();
    assert!(
        seen.lock()
            .unwrap()
            .last()
            .unwrap()
            .url
            .ends_with("&query=&artistCount=0&albumCount=0&songCount=500&songOffset=1000")
    );
    assert_eq!(
        (
            t[0].track.item.album_id.as_deref(),
            t[0].play_count,
            t[0].created
        ),
        (Some("a1"), Some(2), Some(2000))
    );
}

/// The similar-song endpoints and their reply parts; Navidrome without
/// an agent answers `similarSongs: {}` (none), not an error.
#[spectra_rt::test]
async fn subsonic_similar_songs() {
    let (t, seen) = fake_transport(|req| {
        if req.url.contains("/rest/getSimilarSongs?") {
            json(r#"{"subsonic-response":{"status":"ok","similarSongs":{}}}"#)
        } else if req.url.contains("/rest/getSimilarSongs2?") {
            json(
                r#"{"subsonic-response":{"status":"ok","similarSongs2":{"song":[
                {"id":"s1","title":"One","artist":"B","artistId":"ar-b","albumId":"al-b","duration":200},
                {"id":"","title":"broken"}]}}}"#,
            )
        } else if req.url.contains("/rest/getTopSongs?") {
            json(
                r#"{"subsonic-response":{"status":"ok","topSongs":{"song":[{"id":"s2","title":"Two","artist":"A","coverArt":"c2"}]}}}"#,
            )
        } else {
            json(r#"{"subsonic-response":{"status":"failed","error":{"code":70}}}"#)
        }
    });
    let c = client("", store(&[("music/home", "pw")]), t).await.unwrap();
    assert!(c.similar_songs("t 1", 7).await.unwrap().is_empty());
    let s2 = c.similar_songs2("ar-a", 7).await.unwrap();
    assert_eq!(s2.len(), 1);
    assert_eq!(
        (
            s2[0].item.id.as_str(),
            s2[0].item.artist_id.as_deref(),
            s2[0].item.auto
        ),
        ("s1", Some("ar-b"), false)
    );
    assert_eq!(s2[0].cover.as_deref(), Some("al-b"));
    let top = c.top_songs("A & B", 7).await.unwrap();
    assert_eq!(
        (top[0].item.id.as_str(), top[0].cover.as_deref()),
        ("s2", Some("c2"))
    );
    let urls: Vec<String> = seen.lock().unwrap().iter().map(|r| r.url.clone()).collect();
    assert!(urls[0].ends_with("&id=t%201&count=7"), "{}", urls[0]);
    assert!(urls[1].ends_with("&id=ar-a&count=7"), "{}", urls[1]);
    assert!(
        urls[2].ends_with("&artist=A%20%26%20B&count=7"),
        "{}",
        urls[2]
    );
}
