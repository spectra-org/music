//! What a provider can do: the media kinds it serves and its
//! features. `state.music.accounts` carries both; the app shows a feature
//! only where some account has it.

use crate::model::MediaKind;

/// The server type of an account (`[[music.accounts]] kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, schemars::JsonSchema)]
pub enum ProviderKind {
    Subsonic,
    Audiobookshelf,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Subsonic => "subsonic",
            Self::Audiobookshelf => "audiobookshelf",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Feature {
    Search,
    Playlists,
    Star,
    Rate,
    Scrobble,
    Lyrics,
    Similar,
    ProgressSync,
    Cover,
    Genres,
    ReleaseTypes,
    Downloads,
}

impl Feature {
    pub const ALL: [Feature; 12] = [
        Self::Search,
        Self::Playlists,
        Self::Star,
        Self::Rate,
        Self::Scrobble,
        Self::Lyrics,
        Self::Similar,
        Self::ProgressSync,
        Self::Cover,
        Self::Genres,
        Self::ReleaseTypes,
        Self::Downloads,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Search => "search",
            Self::Playlists => "playlists",
            Self::Star => "star",
            Self::Rate => "rate",
            Self::Scrobble => "scrobble",
            Self::Lyrics => "lyrics",
            Self::Similar => "similar",
            Self::ProgressSync => "progress_sync",
            Self::Cover => "cover",
            Self::Genres => "genres",
            Self::ReleaseTypes => "release_types",
            Self::Downloads => "downloads",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub kinds: Vec<MediaKind>,
    pub features: Vec<Feature>,
}

impl Capabilities {
    pub fn new(kinds: &[MediaKind], features: &[Feature]) -> Self {
        let mut c = Self {
            kinds: kinds.to_vec(),
            features: features.to_vec(),
        };
        c.kinds.sort();
        c.kinds.dedup();
        c.features.sort();
        c.features.dedup();
        c
    }

    pub fn serves(&self, k: MediaKind) -> bool {
        self.kinds.contains(&k)
    }

    pub fn has(&self, f: Feature) -> bool {
        self.features.contains(&f)
    }

    pub fn kind_names(&self) -> Vec<String> {
        self.kinds.iter().map(|k| k.as_str().to_string()).collect()
    }

    pub fn feature_names(&self) -> Vec<String> {
        self.features
            .iter()
            .map(|f| f.as_str().to_string())
            .collect()
    }
}
