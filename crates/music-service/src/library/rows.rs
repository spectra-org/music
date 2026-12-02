//! Rows of the store as the source's items (albums, artists, playlists,
//! tracks with their album's cover).

use rusqlite::Row;
use spectra_music_core::model::{MusicAlbum, MusicArtist, MusicDisc, MusicPlaylist, MusicTrack};

use super::release;
use crate::source::{Album, Artist, Covered, Playlist, Track};
use spectra_music_core::provider::ids;

/// An album's disc subtitles as stored (a JSON list; none: NULL).
pub(super) fn discs_json(d: &[MusicDisc]) -> Option<String> {
    (!d.is_empty()).then(|| serde_json::to_string(d).unwrap_or_default())
}

fn discs_of(s: Option<String>) -> Vec<MusicDisc> {
    s.and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// The account of the row (its id's prefix).
fn acc(r: &Row) -> rusqlite::Result<String> {
    let id: String = r.get("id")?;
    Ok(ids::account_of(&id).to_string())
}

pub(super) fn album_row(r: &Row) -> rusqlite::Result<Album> {
    Ok(Covered::new(
        MusicAlbum {
            id: r.get("id")?,
            account: acc(r)?,
            name: r.get("name")?,
            artist: r.get("artist")?,
            artist_id: r.get("artist_id")?,
            year: r.get("year")?,
            songs: r.get("songs")?,
            duration: r.get("duration")?,
            cover: None,
            starred: r.get("starred")?,
            play_count: r.get::<_, Option<i64>>("play_count")?.map(|c| c as u64),
            release: match r.get::<_, Option<String>>("release")? {
                Some(x) if !x.is_empty() => x,
                _ => release::guess(r.get("songs")?).to_string(),
            },
            discs: discs_of(r.get("discs")?),
        },
        r.get("cover")?,
    ))
}

pub(super) fn artist_row(r: &Row) -> rusqlite::Result<Artist> {
    Ok(Covered::new(
        MusicArtist {
            id: r.get("id")?,
            account: acc(r)?,
            name: r.get("name")?,
            albums: r.get("albums")?,
            cover: None,
            starred: r.get("starred")?,
        },
        r.get("cover")?,
    ))
}

pub(super) fn playlist_row(r: &Row) -> rusqlite::Result<Playlist> {
    Ok(Covered::new(
        MusicPlaylist {
            id: r.get("id")?,
            account: acc(r)?,
            name: r.get("name")?,
            songs: r.get("songs")?,
            duration: r.get("duration")?,
            cover: None,
            owner: r.get("owner")?,
        },
        r.get("cover")?,
    ))
}

pub(super) fn track_row(r: &Row) -> rusqlite::Result<Track> {
    Ok(Covered::new(
        MusicTrack {
            id: r.get("id")?,
            account: acc(r)?,
            title: r.get("title")?,
            artist: r.get("artist")?,
            artist_id: r.get("artist_id")?,
            album: r.get("album")?,
            album_id: r.get("album_id")?,
            track: r.get("track")?,
            disc: r.get("disc")?,
            year: r.get("year")?,
            duration: r.get("duration")?,
            cover: None,
            starred: r.get("starred")?,
            auto: false,
            media: Default::default(),
        },
        r.get("cover")?,
    ))
}

/// Track columns with the album's cover first (`t`: the track table alias).
pub(super) const TRACK_COLS: &str = "t.id, t.title, t.artist, t.artist_id, t.album, t.album_id, t.track, \
     t.disc, t.year, t.duration, t.starred, COALESCE(a.cover, t.cover) AS cover";
