//! `[music.spoken]`: podcasts and audiobooks: smart rewind on resume and
//! how often the provider's progress is read while nothing plays here.

use anyhow::bail;
use serde::Deserialize;

#[derive(Deserialize, Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Spoken {
    /// Resuming after a pause starts a little earlier: about 1 s after
    /// 10 s, 5 s after a minute, 10 s after 10 minutes, 20 s after an
    /// hour, up to `rewind_max_s`; never into the chapter before. Never
    /// for music.
    pub smart_rewind: bool,
    /// The most smart rewind goes back, seconds (0-300).
    #[schemars(range(min = 0, max = 300))]
    pub rewind_max_s: u32,
    /// Seconds between reads of the provider's progress (another device
    /// listened) while nothing plays here; 0: only before playing
    /// (15-3600 otherwise).
    #[schemars(range(min = 0, max = 3600))]
    pub progress_refresh_s: u32,
}

impl Default for Spoken {
    fn default() -> Self {
        Self {
            smart_rewind: true,
            rewind_max_s: 30,
            progress_refresh_s: 60,
        }
    }
}

impl Spoken {
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.rewind_max_s > 300 {
            bail!(
                "spoken: rewind_max_s must be 0-300, got {}",
                self.rewind_max_s
            );
        }
        let r = self.progress_refresh_s;
        if r != 0 && !(15..=3600).contains(&r) {
            bail!("spoken: progress_refresh_s must be 0 or 15-3600, got {r}");
        }
        Ok(())
    }
}
