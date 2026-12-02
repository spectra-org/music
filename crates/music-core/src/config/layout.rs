//! `[music.layout]`: the music app's starting layout. Values and
//! limits as the shell's `shell/modules/music/layout.js` checks them; its
//! "Copy config" writes exactly these keys.

use std::collections::BTreeSet;

use crate::model::{MusicLayoutInfo, MusicLayoutSection};
use anyhow::bail;
use serde::Deserialize;

str_enum!(
    /// `sidebar` with playlists, `rail`, `tabs` or a `bottom` bar.
    Nav { Sidebar => "sidebar", Rail => "rail", Tabs => "tabs", Bottom => "bottom" } default Sidebar
);
str_enum!(
    /// A right `panel`, a `bar`, or both.
    NowPlaying { Panel => "panel", Bar => "bar", BarPanel => "bar+panel" } default Panel
);
str_enum!(
    /// Edit `inplace` or in a `sheet`.
    Edit { Inplace => "inplace", Sheet => "sheet" } default Inplace
);
str_enum!(
    /// How a spoken section with two or more libraries picks one: a menu on
    /// its `header` (default) or a `switch`.
    LibrarySwitch { Header => "header", Switch => "switch" } default Header
);
str_enum!(
    /// Albums with two or more discs: a header row per disc, or "1-01"
    /// numbers with a divider.
    Discs { Headers => "headers", Compact => "compact" } default Headers
);
str_enum!(
    /// The right panel's top: `none` (default) or a `title` ("Now playing"
    /// and a close button; only with `now_playing = "bar+panel"`).
    PanelHead { Hidden => "none", Title => "title" } default Hidden
);
str_enum!(
    /// What now playing lists beside a book or an episode: its `chapters`
    /// only (default; nothing for an episode without), or
    /// `chapters+queue` (Chapters | Up next, an episode Up next | Lyrics).
    SpokenPanel { Chapters => "chapters", ChaptersQueue => "chapters+queue" } default Chapters
);
str_enum!(
    Page {
        Home => "home", Albums => "albums", Artists => "artists", Songs => "songs",
        Playlists => "playlists", Genres => "genres", Search => "search", Queue => "queue",
        Now => "now", Lyrics => "lyrics"
    } default Home
);
str_enum!(
    SectionKind {
        Recent => "recent", Newest => "newest", Frequent => "frequent", Starred => "starred",
        Random => "random", Playlist => "playlist", Genre => "genre",
        TopArtists => "top_artists", RecentSongs => "recent_songs", TopSongs => "top_songs",
        ContinueBooks => "continue_books", ContinueEpisodes => "continue_episodes"
    } default Recent
);
str_enum!(
    SectionLook { Shelf => "shelf", Grid => "grid", List => "list", PlaylistHero => "playlist-hero" } default Shelf
);
str_enum!(Size { S => "s", M => "m", L => "l" } default M);

/// `[[music.layout.home]]`: one Home section. Unset values are the
/// shell's defaults for the kind.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// What the section lists (`playlist` and `genre` need `source`).
    pub kind: SectionKind,
    /// Shelf, grid, list or playlist hero; unset: the kind's default.
    #[serde(default)]
    pub look: Option<SectionLook>,
    /// Item size, `s` | `m` | `l` (unset: `m`).
    #[serde(default)]
    pub size: Option<Size>,
    /// 1-3.
    #[serde(default)]
    #[schemars(range(min = 1, max = 3))]
    pub rows: Option<u8>,
    /// 1-60.
    #[serde(default)]
    #[schemars(range(min = 1, max = 60))]
    pub count: Option<u32>,
    /// At most 80 characters.
    #[serde(default)]
    pub title: Option<String>,
    /// A playlist id (`playlist`) or a genre name (`genre`).
    #[serde(default)]
    pub source: Option<String>,
    /// An "All" button on the section header (unset: true).
    #[serde(default)]
    pub all: Option<bool>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    pub nav: Nav,
    pub now_playing: NowPlaying,
    pub edit: Edit,
    pub library_switch: LibrarySwitch,
    pub discs: Discs,
    pub panel_head: PanelHead,
    pub spoken_panel: SpokenPanel,
    /// The navigation's pages in order; `None`: the shell's default set.
    pub pages: Option<Vec<Page>>,
    /// Home's sections; empty: `[music] home` / `home_look`.
    pub home: Vec<Section>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            nav: Nav::Sidebar,
            now_playing: NowPlaying::Panel,
            edit: Edit::Inplace,
            library_switch: LibrarySwitch::Header,
            discs: Discs::Headers,
            panel_head: PanelHead::Hidden,
            spoken_panel: SpokenPanel::Chapters,
            pages: None,
            home: Vec::new(),
        }
    }
}

impl Layout {
    pub fn validate(&self) -> anyhow::Result<()> {
        let mut seen = BTreeSet::new();
        for p in self.pages.iter().flatten() {
            if !seen.insert(*p) {
                bail!("layout: pages: {:?} is listed twice", p.as_str());
            }
        }
        for (i, s) in self.home.iter().enumerate() {
            let at = format!("layout: home[{i}]");
            if s.rows.is_some_and(|r| !(1..=3).contains(&r)) {
                bail!("{at}: rows must be 1-3");
            }
            if s.count.is_some_and(|c| !(1..=60).contains(&c)) {
                bail!("{at}: count must be 1-60");
            }
            if s.title.as_ref().is_some_and(|t| t.chars().count() > 80) {
                bail!("{at}: title must be at most 80 characters");
            }
            if s.source.as_ref().is_some_and(|t| t.len() > 256) {
                bail!("{at}: source must be at most 256 characters");
            }
        }
        Ok(())
    }

    /// `state.music.layout`.
    pub fn info(&self) -> MusicLayoutInfo {
        let d = MusicLayoutInfo::default();
        MusicLayoutInfo {
            nav: self.nav.as_str().into(),
            now_playing: self.now_playing.as_str().into(),
            edit: self.edit.as_str().into(),
            library_switch: self.library_switch.as_str().into(),
            discs: self.discs.as_str().into(),
            panel_head: self.panel_head.as_str().into(),
            spoken_panel: self.spoken_panel.as_str().into(),
            pages: match &self.pages {
                Some(p) => p.iter().map(|x| x.as_str().to_string()).collect(),
                None => d.pages,
            },
            home: self
                .home
                .iter()
                .map(|s| MusicLayoutSection {
                    kind: s.kind.as_str().into(),
                    look: s.look.map(|x| x.as_str().into()),
                    size: s.size.map(|x| x.as_str().into()),
                    rows: s.rows,
                    count: s.count,
                    title: s.title.clone(),
                    source: s.source.clone(),
                    all: s.all.unwrap_or(true),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Config;

    #[derive(serde::Deserialize)]
    struct Whole {
        music: Config,
    }

    fn parse(s: &str) -> Config {
        let c = toml::from_str::<Whole>(s).unwrap().music;
        c.validate().unwrap();
        c
    }

    fn err(s: &str) -> String {
        match toml::from_str::<Whole>(s) {
            Ok(w) => w.music.validate().unwrap_err().to_string(),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn defaults_publish_the_shells_defaults() {
        let i = Config::default().layout.info();
        assert_eq!(i, crate::model::MusicLayoutInfo::default());
        assert!(i.home.is_empty(), "the older home keys then");
        assert_eq!(i.library_switch, "header");
        assert_eq!(
            (i.panel_head.as_str(), i.spoken_panel.as_str()),
            ("none", "chapters")
        );
    }

    /// The exact text the shell's "Copy config" (layout.js `toToml`) writes
    /// for a layout with every kind of line in it.
    const COPIED: &str = r#"[music.layout]
nav = "rail"
now_playing = "bar+panel"
edit = "sheet"
library_switch = "switch"
discs = "compact"
panel_head = "title"
spoken_panel = "chapters+queue"
pages = ["home", "songs", "genres", "albums", "search", "queue"]

[[music.layout.home]]
kind = "recent"
look = "shelf"
size = "m"
rows = 1
count = 20

[[music.layout.home]]
kind = "genre"
look = "grid"
size = "l"
rows = 2
count = 12
title = "Jazz \"night\""
source = "Jazz"

[[music.layout.home]]
kind = "playlist"
look = "playlist-hero"
size = "s"
rows = 1
count = 6
source = "pl-1"
all = false

[[music.layout.home]]
kind = "top_songs"
look = "list"
size = "m"
rows = 3
count = 60

[music.lyrics]
look = "strip"
"#;

    #[test]
    fn copied_config_round_trips() {
        let c = parse(&format!("[music]\nenable = true\n{COPIED}"));
        let i = c.layout.info();
        assert_eq!(
            (i.nav.as_str(), i.now_playing.as_str(), i.edit.as_str()),
            ("rail", "bar+panel", "sheet")
        );
        assert_eq!(i.library_switch, "switch");
        assert_eq!(
            (
                i.discs.as_str(),
                i.panel_head.as_str(),
                i.spoken_panel.as_str()
            ),
            ("compact", "title", "chapters+queue")
        );
        assert_eq!(
            i.pages,
            ["home", "songs", "genres", "albums", "search", "queue"]
        );
        assert_eq!(i.home.len(), 4);
        let g = &i.home[1];
        assert_eq!(
            (g.kind.as_str(), g.look.as_deref(), g.size.as_deref()),
            ("genre", Some("grid"), Some("l"))
        );
        assert_eq!((g.rows, g.count), (Some(2), Some(12)));
        assert_eq!(g.title.as_deref(), Some("Jazz \"night\""));
        assert_eq!(g.source.as_deref(), Some("Jazz"));
        assert!(g.all);
        assert!(!i.home[2].all);
        assert_eq!(c.lyrics.look.as_str(), "strip");
        // Every page hidden: `pages = []` (also what the shell writes).
        let c = parse("[music.layout]\npages = []\n");
        assert!(c.layout.info().pages.is_empty());
    }

    #[test]
    fn sections_publish_null_for_unset() {
        // Continue listening per kind.
        for k in ["continue_books", "continue_episodes"] {
            let c = parse(&format!("[[music.layout.home]]\nkind = \"{k}\"\n"));
            assert_eq!(c.layout.info().home[0].kind, k);
        }
        let c = parse("[[music.layout.home]]\nkind = \"top_artists\"\n");
        let v = serde_json::to_value(c.layout.info()).unwrap();
        assert_eq!(
            v["home"][0],
            serde_json::json!({"kind":"top_artists","look":null,"size":null,"rows":null,"count":null,"title":null,"source":null,"all":true})
        );
    }

    #[test]
    fn bad_values_are_refused() {
        assert!(err("[music.layout]\nnav = \"drawer\"\n").contains("nav"));
        assert!(err("[music.layout]\npanel_head = \"close\"\n").contains("panel_head"));
        assert!(err("[music.layout]\nspoken_panel = \"queue\"\n").contains("spoken_panel"));
        assert!(err("[music.layout]\npages = [\"home\", \"home\"]\n").contains("twice"));
        assert!(err("[music.layout]\npages = [\"library\"]\n").contains("pages"));
        assert!(err("[[music.layout.home]]\nkind = \"weather\"\n").contains("kind"));
        assert!(
            err("[[music.layout.home]]\nkind = \"recent\"\nlook = \"carousel\"\n").contains("look")
        );
        assert!(err("[[music.layout.home]]\nkind = \"recent\"\nsize = \"xl\"\n").contains("size"));
        assert!(err("[[music.layout.home]]\nkind = \"recent\"\nrows = 4\n").contains("rows"));
        assert!(err("[[music.layout.home]]\nkind = \"recent\"\ncount = 0\n").contains("count"));
        assert!(err("[[music.layout.home]]\nkind = \"recent\"\ncount = 61\n").contains("count"));
        let long = "x".repeat(81);
        assert!(
            err(&format!(
                "[[music.layout.home]]\nkind = \"recent\"\ntitle = \"{long}\"\n"
            ))
            .contains("title")
        );
        assert!(
            err("[[music.layout.home]]\nkind = \"recent\"\nsourceName = \"x\"\n")
                .contains("unknown")
        );
        assert!(err("[music.layout]\ncollapsed = true\n").contains("unknown"));
        assert!(err("[music.layout]\nlibrary_switch = \"tabs\"\n").contains("library_switch"));
    }
}
