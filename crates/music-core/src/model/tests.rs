//! Wire-format tests of the music types.

use super::*;

#[test]
fn items_carry_their_kind() {
    let t = MusicItem::Track(MusicTrack {
        id: "t1".into(),
        ..Default::default()
    });
    let v = serde_json::to_value(&t).unwrap();
    assert_eq!(v["kind"], "track");
    let back: MusicItem = serde_json::from_value(v).unwrap();
    assert_eq!(back, t);
    let a: MusicItem = serde_json::from_str(
        r#"{"kind":"album","id":"a","name":"","artist":"","artist_id":null,"year":null,"songs":1,"duration":1,"cover":null,"starred":false,"play_count":null}"#,
    )
    .unwrap();
    assert!(matches!(a, MusicItem::Album(_)));
    let g = MusicItem::Genre(MusicGenre {
        id: "Rock".into(),
        name: "Rock".into(),
        albums: 2,
        songs: 9,
    });
    let s = serde_json::to_string(&g).unwrap();
    assert_eq!(
        s,
        r#"{"kind":"genre","id":"Rock","name":"Rock","albums":2,"songs":9}"#
    );
    assert_eq!(serde_json::from_str::<MusicItem>(&s).unwrap(), g);
    let shelf = MusicEntry::Shelf {
        shelf: "recent".into(),
        items: vec![],
    };
    assert_eq!(
        serde_json::to_string(&shelf).unwrap(),
        r#"{"shelf":"recent","items":[]}"#
    );
}

#[test]
fn lyrics_shape() {
    let l = MusicLyrics {
        synced: true,
        source: "server".into(),
        lines: vec![
            MusicLyricLine {
                start: Some(1200),
                text: "a".into(),
            },
            MusicLyricLine {
                start: None,
                text: "b".into(),
            },
        ],
        lang: Some("eng".into()),
    };
    assert_eq!(
        serde_json::to_string(&l).unwrap(),
        r#"{"synced":true,"source":"server","lines":[{"start":1200,"text":"a"},{"start":null,"text":"b"}],"lang":"eng"}"#
    );
    assert_eq!(
        serde_json::to_string(&MusicLyricsInfo::default()).unwrap(),
        r#"{"enable":true,"online":false,"look":"cover","offset_ms":0}"#
    );
    // Older daemons: no lyrics in state.music.
    let i: MusicInfo = serde_json::from_value({
        let mut v = serde_json::to_value(MusicInfo::default()).unwrap();
        v.as_object_mut().unwrap().remove("lyrics");
        v
    })
    .unwrap();
    assert_eq!(i.lyrics, MusicLyricsInfo::default());
}

#[test]
fn autoplay_entries_and_state() {
    // `auto` only on queued suggestions; absent otherwise.
    let t = MusicTrack {
        id: "t1".into(),
        ..Default::default()
    };
    let v = serde_json::to_value(&t).unwrap();
    assert!(v.get("auto").is_none(), "{v}");
    let a = MusicTrack { auto: true, ..t };
    let v = serde_json::to_value(&a).unwrap();
    assert_eq!(v["auto"], true);
    assert_eq!(serde_json::from_value::<MusicTrack>(v).unwrap(), a);
    // An older service's state has no autoplay part: the defaults.
    let i = MusicInfo::default();
    assert_eq!(
        (i.autoplay.on, i.autoplay.enable, i.autoplay.history),
        (true, true, 50)
    );
    assert_eq!(i.autoplay.source, "subsonic");
    let mut v = serde_json::to_value(&i).unwrap();
    v.as_object_mut().unwrap().remove("autoplay");
    let back: MusicInfo = serde_json::from_value(v).unwrap();
    assert_eq!(back.autoplay, MusicAutoplayInfo::default());
}
