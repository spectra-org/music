//! `[music.autoplay]`: keep playing similar music when the queue
//! runs out, and where the suggestions come from.

use anyhow::bail;
use serde::Deserialize;

str_enum!(
    /// Where suggestions come from: the server's Subsonic endpoints
    /// (`getSimilarSongs2`, `getSimilarSongs`, `getTopSongs`; an AudioMuse
    /// Navidrome plugin answers these too), or AudioMuse-AI's own API
    /// (not built yet: rejected).
    AutoplaySource { Subsonic => "subsonic", Audiomuse => "audiomuse" } default Subsonic
);

#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Autoplay {
    /// Autoplay's starting value; the queue toggle overrides it until this
    /// changes in the config.
    pub enable: bool,
    /// Tracks played this recently are not suggested again (0-1000).
    #[schemars(range(min = 0, max = 1000))]
    pub history: u32,
    pub source: AutoplaySource,
}

impl Default for Autoplay {
    fn default() -> Self {
        Self {
            enable: true,
            history: 50,
            source: AutoplaySource::Subsonic,
        }
    }
}

impl Autoplay {
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.history > 1000 {
            bail!("autoplay: history must be 0-1000, got {}", self.history);
        }
        if self.source == AutoplaySource::Audiomuse {
            bail!(
                "autoplay: source = \"audiomuse\" is not built yet (085 Open); use \"subsonic\" (an AudioMuse Navidrome plugin answers it)"
            );
        }
        Ok(())
    }
}
