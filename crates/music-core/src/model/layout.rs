//! `state.music.layout`: the `[music.layout]` settings, the music
//! app's starting layout. Field names as the shell's `layout.js` reads them.

use serde::{Deserialize, Serialize};

/// One Home section (`[[music.layout.home]]`). Unset fields are `null`:
/// the shell picks the kind's default (look, count) then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicLayoutSection {
    /// `recent`, `newest`, `frequent`, `starred`, `random`, `playlist`,
    /// `genre`, `top_artists`, `recent_songs`, `top_songs`.
    pub kind: String,
    /// `shelf`, `grid`, `list` or `playlist-hero`.
    pub look: Option<String>,
    /// `s`, `m` or `l`.
    pub size: Option<String>,
    /// 1-3 (shelf and grid).
    pub rows: Option<u8>,
    /// Items shown, 1-60.
    pub count: Option<u32>,
    /// `None`: the kind's title.
    pub title: Option<String>,
    /// A playlist id or a genre name (kinds `playlist`, `genre`).
    pub source: Option<String>,
    /// The "All" button.
    pub all: bool,
}

impl Default for MusicLayoutSection {
    fn default() -> Self {
        Self {
            kind: "recent".into(),
            look: None,
            size: None,
            rows: None,
            count: None,
            title: None,
            source: None,
            all: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MusicLayoutInfo {
    /// `sidebar`, `rail`, `tabs` or `bottom`.
    pub nav: String,
    /// `panel`, `bar` or `bar+panel`.
    pub now_playing: String,
    /// `inplace` or `sheet`.
    pub edit: String,
    /// `header` (a menu on the section header) or `switch`.
    pub library_switch: String,
    /// `headers` (a header per disc) or `compact` ("1-01").
    pub discs: String,
    /// `none` or `title` (the right panel's "Now playing" and close).
    pub panel_head: String,
    /// `chapters` or `chapters+queue` (beside a book or an episode).
    pub spoken_panel: String,
    /// The pages in the navigation, in order.
    pub pages: Vec<String>,
    /// Home's sections; empty: `home` / `home_look`.
    pub home: Vec<MusicLayoutSection>,
}

impl Default for MusicLayoutInfo {
    fn default() -> Self {
        Self {
            nav: "sidebar".into(),
            now_playing: "panel".into(),
            edit: "inplace".into(),
            library_switch: "header".into(),
            discs: "headers".into(),
            panel_head: "none".into(),
            spoken_panel: "chapters".into(),
            pages: [
                "home",
                "albums",
                "artists",
                "songs",
                "playlists",
                "genres",
                "search",
            ]
            .map(String::from)
            .to_vec(),
            home: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape() {
        assert_eq!(
            serde_json::to_string(&MusicLayoutInfo::default()).unwrap(),
            r#"{"nav":"sidebar","now_playing":"panel","edit":"inplace","library_switch":"header","discs":"headers","panel_head":"none","spoken_panel":"chapters","pages":["home","albums","artists","songs","playlists","genres","search"],"home":[]}"#
        );
        assert_eq!(
            serde_json::to_string(&MusicLayoutSection::default()).unwrap(),
            r#"{"kind":"recent","look":null,"size":null,"rows":null,"count":null,"title":null,"source":null,"all":true}"#
        );
    }
}
