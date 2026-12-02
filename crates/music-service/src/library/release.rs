//! An album's release type for the artist page's sections: from
//! OpenSubsonic `releaseTypes` (MusicBrainz primary and secondary types, as
//! Navidrome reads them from tags) and `isCompilation`; without them a
//! guess by track count.

/// `album`, `ep`, `single`, `compilation`, `live`; `appears_on` is the
/// artist page's own (the album artist is someone else).
pub fn classify(types: &[String], compilation: bool, songs: u32) -> &'static str {
    // One tag may hold several ("album;live", as Navidrome passes on a
    // TXXX value).
    let has = |t: &str| {
        types
            .iter()
            .flat_map(|x| x.split([';', '/', ',']))
            .any(|x| x.trim().eq_ignore_ascii_case(t))
    };
    if compilation || has("compilation") {
        "compilation"
    } else if has("live") {
        "live"
    } else if has("ep") {
        "ep"
    } else if has("single") {
        "single"
    } else if has("album") {
        "album"
    } else {
        guess(songs)
    }
}

/// 1-3 tracks a single, 4-6 an EP, else an album (none known: album).
pub fn guess(songs: u32) -> &'static str {
    match songs {
        1..=3 => "single",
        4..=6 => "ep",
        _ => "album",
    }
}

impl super::Library {
    /// Albums by someone else with tracks by `artist`, newest year
    /// first, marked `appears_on`.
    pub(super) fn appears_on(&self, artist: &str) -> Vec<crate::source::Album> {
        let mut v = self.albums_where(
            "SELECT * FROM albums WHERE id IN
               (SELECT DISTINCT album_id FROM tracks WHERE artist_id = ?1)
             AND (artist_id IS NULL OR artist_id != ?1)
             ORDER BY year DESC NULLS LAST, key",
            [artist],
        );
        for a in &mut v {
            a.item.release = "appears_on".into();
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::library::Library;
    use crate::source::{Covered, SyncAlbum, SyncTrack};
    use spectra_music_core::model::{MusicAlbum, MusicArtist, MusicTrack};

    fn album(id: &str, by: &str, release: &str, songs: u32) -> SyncAlbum {
        SyncAlbum::plain(Covered::new(
            MusicAlbum {
                id: id.into(),
                name: id.into(),
                artist_id: Some(by.into()),
                songs,
                release: release.into(),
                ..Default::default()
            },
            None,
        ))
    }

    fn artist(id: &str) -> crate::source::Artist {
        Covered::new(
            MusicArtist {
                id: id.into(),
                name: id.into(),
                ..Default::default()
            },
            None,
        )
    }

    #[test]
    fn artist_albums_carry_their_release_and_appears_on() {
        let mut l = Library::memory();
        let a = vec![
            album("own", "B", "ep", 5),
            album("guessed", "B", "", 2),
            album("theirs", "A", "compilation", 12),
        ];
        l.apply_catalog("", &a, &[artist("A"), artist("B")], &[], false)
            .unwrap();
        let feat = SyncTrack::plain(Covered::new(
            MusicTrack {
                id: "t1".into(),
                artist_id: Some("B".into()),
                album_id: Some("theirs".into()),
                ..Default::default()
            },
            None,
        ));
        l.put_album(&a[2].album, &[feat]).unwrap();
        let (_, albums) = l.artist("B").unwrap();
        let got: Vec<_> = albums
            .iter()
            .map(|x| (x.item.id.as_str(), x.item.release.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("guessed", "single"),
                ("own", "ep"),
                ("theirs", "appears_on")
            ]
        );
        let (_, albums) = l.artist("A").unwrap();
        assert_eq!(albums[0].item.release, "compilation");
    }

    fn t(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn types_first_then_a_guess() {
        assert_eq!(classify(&t(&["Album"]), false, 2), "album");
        assert_eq!(classify(&t(&["EP"]), false, 12), "ep");
        assert_eq!(classify(&t(&["single"]), false, 9), "single");
        assert_eq!(
            classify(&t(&["Album", "Compilation"]), false, 9),
            "compilation"
        );
        assert_eq!(classify(&t(&["Album", "Live"]), false, 9), "live");
        assert_eq!(classify(&t(&["album;live"]), false, 9), "live");
        assert_eq!(
            classify(&t(&["album / compilation"]), false, 9),
            "compilation"
        );
        assert_eq!(classify(&[], true, 9), "compilation");
        assert_eq!(classify(&[], false, 2), "single");
        assert_eq!(classify(&t(&["Other"]), false, 5), "ep");
        assert_eq!(classify(&[], false, 10), "album");
        assert_eq!(guess(0), "album");
    }
}
