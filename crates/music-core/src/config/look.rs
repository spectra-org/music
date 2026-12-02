//! `[theme]` / `[look]` of music.toml: the app's own scheme and look,
//! used only while Spectra's `theme.json` is missing (no Spectra running or
//! installed); Spectra's theme always wins, so both stay in step.

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone, Default, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AppTheme {
    /// A scheme name: `catppuccin-macchiato` (built in) or a file
    /// `~/.config/spectra/schemes/<name>.json` (as Spectra's); or an
    /// absolute or `~/` path to a base16 YAML (light or dark from its
    /// `variant`). A bad file logs and the default applies.
    pub scheme: Option<String>,
}

#[derive(Deserialize, Debug, Clone, Default, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AppLook {
    /// `filled` | `outlined` | `flat`.
    pub style: Option<String>,
    /// `rubik` | `inter` | `geist`.
    pub font: Option<String>,
}

impl AppTheme {
    pub fn validate(&self) -> anyhow::Result<()> {
        let path =
            |s: &str| (s.starts_with('/') && s.len() > 1) || (s.starts_with("~/") && s.len() > 2);
        if let Some(s) = &self.scheme
            && !path(s)
            && (!(1..=64).contains(&s.len())
                || !s
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
        {
            anyhow::bail!(
                "theme: scheme {s:?} must be 1-64 letters, digits, '-' or '_', or an absolute or ~/ path"
            );
        }
        Ok(())
    }
}

impl AppLook {
    pub fn validate(&self) -> anyhow::Result<()> {
        if let Some(s) = &self.style
            && !matches!(s.as_str(), "filled" | "outlined" | "flat")
        {
            anyhow::bail!("look: style must be filled, outlined or flat, got {s:?}");
        }
        if let Some(f) = &self.font
            && !matches!(f.as_str(), "rubik" | "inter" | "geist")
        {
            anyhow::bail!("look: font must be rubik, inter or geist, got {f:?}");
        }
        Ok(())
    }

    pub fn is_set(&self) -> bool {
        self.style.is_some() || self.font.is_some()
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn music_toml_look_parses_and_checks() {
        let c = crate::config::parse_music_toml(
            "[theme]\nscheme = \"nord\"\n[look]\nstyle = \"flat\"\nfont = \"inter\"\n",
        )
        .unwrap();
        assert_eq!(c.theme.scheme.as_deref(), Some("nord"));
        assert_eq!(c.look.style.as_deref(), Some("flat"));
        assert!(crate::config::parse_music_toml("[look]\nstyle = \"round\"\n").is_err());
        assert!(crate::config::parse_music_toml("[theme]\nscheme = \"../x\"\n").is_err());
        assert!(crate::config::parse_music_toml("[theme]\nscheme = \"~\"\n").is_err());
        for ok in ["/nix/store/x/a.yaml", "~/a.yaml"] {
            let t = format!("[theme]\nscheme = \"{ok}\"\n");
            assert!(crate::config::parse_music_toml(&t).is_ok(), "{ok}");
        }
        assert!(crate::config::parse_music_toml("[look]\ncolour = 1\n").is_err());
    }
}
