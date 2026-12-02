//! `[music.podcasts]`: the order a show's
//! episodes come in (and continue in) unless the show has its own, and
//! whether the show's next episode is queued while one plays.

use serde::Deserialize;

str_enum!(
    /// A show's episodes oldest first (from the first episode on, the
    /// default: how you listen) or newest first.
    PodcastOrder { Oldest => "oldest", Newest => "newest" } default Oldest
);

impl PodcastOrder {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "oldest" => Some(Self::Oldest),
            "newest" => Some(Self::Newest),
            _ => None,
        }
    }
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Podcasts {
    pub order: PodcastOrder,
    /// While an episode plays and nothing comes after it, the show's next
    /// one (in its order) is queued.
    pub play_next: bool,
}

impl Default for Podcasts {
    fn default() -> Self {
        Self {
            order: PodcastOrder::Oldest,
            play_next: true,
        }
    }
}
