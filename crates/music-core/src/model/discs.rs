//! Album discs: a disc's subtitle and the order an album's
//! tracks are listed and queued in.

use serde::{Deserialize, Serialize};

use super::MusicTrack;

/// A disc subtitle (OpenSubsonic `discTitles`): only discs that have one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicDisc {
    pub disc: u32,
    pub title: String,
}

/// Sort key of a track within its album: disc, then track number. A track
/// without a disc counts as disc 1, one without a number goes last on its
/// disc (a stable sort keeps the server's order among those).
pub fn disc_order(t: &MusicTrack) -> (u32, u32) {
    (t.disc.unwrap_or(1), t.track.unwrap_or(u32::MAX))
}

/// An album's tracks by disc, then track number (servers may list them by
/// title or file path).
pub fn sort_by_disc<T>(tracks: &mut [T], track: impl Fn(&T) -> &MusicTrack) {
    tracks.sort_by_key(|t| disc_order(track(t)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, disc: Option<u32>, track: Option<u32>) -> MusicTrack {
        MusicTrack {
            id: id.into(),
            disc,
            track,
            ..Default::default()
        }
    }

    #[test]
    fn by_disc_then_track() {
        let mut v = vec![
            t("2-1", Some(2), Some(1)),
            t("1-2", Some(1), Some(2)),
            t("none", None, None),
            t("1-1", None, Some(1)),
            t("2-0", Some(2), None),
            t("1-3", Some(1), Some(3)),
        ];
        sort_by_disc(&mut v, |x| x);
        let ids: Vec<&str> = v.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["1-1", "1-2", "1-3", "none", "2-1", "2-0"]);
    }

    #[test]
    fn shape() {
        let d = MusicDisc {
            disc: 2,
            title: "Open Water".into(),
        };
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            r#"{"disc":2,"title":"Open Water"}"#
        );
    }
}
