//! Which file the music config comes from: `SPECTRA_MUSIC_CONFIG`, else
//! `music.toml` beside Spectra's config, else its `[music]` table, else the
//! defaults (see `spectra_servicekit::config`).

use super::Config;
use crate::paths::{APP, Env};

pub use spectra_servicekit::config::Source;

impl spectra_servicekit::config::AppConfig for Config {
    fn set_enable_set(&mut self, set: bool) {
        self.enable_set = set;
    }

    fn validate(&self) -> anyhow::Result<()> {
        Config::validate(self)
    }
}

/// The source by the rules above (looks at the disk).
pub fn source(env: Env) -> Source {
    APP.config_source(env)
}

/// Reads and checks the config from `src`.
pub fn load(src: &Source) -> anyhow::Result<Config> {
    APP.load(src)
}

/// A music.toml's text.
pub fn parse_music_toml(text: &str) -> anyhow::Result<Config> {
    APP.parse_own(text)
}

/// Spectra's config.toml text: only its `[music]` table counts here.
pub fn parse_spectra_toml(text: &str) -> anyhow::Result<Config> {
    APP.parse_spectra(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn music_toml_first_then_spectra_then_defaults() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().to_path_buf();
        let cfg = d.join("spectra");
        std::fs::create_dir_all(&cfg).unwrap();
        let home = d.to_string_lossy().to_string();
        let env = |k: &str| -> Option<OsString> {
            match k {
                "XDG_CONFIG_HOME" => Some(home.clone().into()),
                _ => None,
            }
        };
        assert_eq!(source(&env), Source::Default);
        std::fs::write(cfg.join("config.toml"), "[music]\nplace = \"drawer\"\n").unwrap();
        assert_eq!(source(&env), Source::Spectra(cfg.join("config.toml")));
        let c = load(&source(&env)).unwrap();
        assert!(!c.enable);
        assert_eq!(c.place.as_str(), "drawer");
        std::fs::write(cfg.join("music.toml"), "place = \"float\"\n").unwrap();
        assert_eq!(source(&env), Source::App(cfg.join("music.toml")));
        let c = load(&source(&env)).unwrap();
        assert!(c.enable, "enable defaults to true in music.toml");
        assert_eq!(c.place.as_str(), "float");
        let explicit = d.join("elsewhere.toml");
        let env2 = |k: &str| -> Option<OsString> {
            match k {
                "SPECTRA_MUSIC_CONFIG" => Some(explicit.clone().into()),
                "XDG_CONFIG_HOME" => Some(home.clone().into()),
                _ => None,
            }
        };
        assert_eq!(source(&env2), Source::App(explicit.clone()));
        assert!(
            load(&source(&env2)).unwrap().enable,
            "missing: defaults, on"
        );
    }

    #[test]
    fn errors_name_the_file_and_key() {
        assert!(parse_music_toml("enable = false\n").is_ok_and(|c| !c.enable));
        let e = format!(
            "{:#}",
            parse_music_toml("place = \"sideways\"\n").unwrap_err()
        );
        assert!(e.contains("place"), "{e}");
        let e = format!(
            "{:#}",
            parse_music_toml("place = \"drawer\"\nposition = \"center\"\n").unwrap_err()
        );
        assert!(e.contains("music: place"), "{e}");
        assert!(parse_spectra_toml("[bar]\nwhatever = 1\n").is_ok_and(|c| !c.enable));
        let e = format!(
            "{:#}",
            load(&Source::Spectra("/nonexistent/c.toml".into())).unwrap_err()
        );
        assert!(e.contains("/nonexistent/c.toml"), "{e}");
    }
}
