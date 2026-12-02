//! Media kinds: what an item is, beyond its list kind. Music is what
//! every Subsonic server has; podcasts and audiobooks come from providers
//! like Audiobookshelf and play by other rules (resume, speed,
//! chapters, progress synced to the provider).

use serde::{Deserialize, Serialize};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    #[default]
    Music,
    Podcast,
    Audiobook,
}

impl MediaKind {
    pub const ALL: [MediaKind; 3] = [Self::Music, Self::Podcast, Self::Audiobook];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Podcast => "podcast",
            Self::Audiobook => "audiobook",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    pub fn is_music(&self) -> bool {
        *self == Self::Music
    }
}
