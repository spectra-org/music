//! The app's own look (083): music.toml `[theme]` / `[look]` written to
//! `<state>/spectra/music/theme.json` in the shape of Spectra's theme.json
//! ({scheme, colours, style, font}). The shared QML kit uses it only while
//! Spectra's own file is missing; without these keys the file is removed
//! (the kit's built-in default applies).

use std::path::{Path, PathBuf};

use spectra_music_core::Config;
use spectra_theme_file::scheme_yaml;

const BUILT_IN: &str = "catppuccin-macchiato";

fn empty() -> serde_json::Value {
    serde_json::Value::Object(Default::default())
}

/// An absolute or `~/` path: a base16 YAML, as Spectra's `theme.scheme`.
fn yaml_path(scheme: &str) -> Option<PathBuf> {
    if let Some(rest) = scheme.strip_prefix("~/") {
        return Some(PathBuf::from(std::env::var_os("HOME")?).join(rest));
    }
    scheme.starts_with('/').then(|| PathBuf::from(scheme))
}

/// A base16 YAML's roles and `dark`/`light`; `None` (logged) when unreadable.
fn from_yaml(path: &Path) -> Option<(serde_json::Value, &'static str)> {
    let parsed = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| scheme_yaml::parse(&t));
    match parsed {
        Ok(s) => Some((
            serde_json::json!(scheme_yaml::roles(&s.base16, s.dark)),
            if s.dark { "dark" } else { "light" },
        )),
        Err(e) => {
            eprintln!("music: theme: {}: {e}; the default applies", path.display());
            None
        }
    }
}

/// A scheme's colours: `<schemes>/<name>.json` (Spectra's format, 047), or
/// none for the built-in one (the kit has it) or a missing file (logged).
fn colours(scheme: &str, schemes: Option<&Path>) -> serde_json::Value {
    let empty = empty();
    if scheme == BUILT_IN {
        return empty;
    }
    let Some(p) = schemes.map(|d| d.join(format!("{scheme}.json"))) else {
        return empty;
    };
    match std::fs::read_to_string(&p)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&t).ok())
    {
        Some(m) => serde_json::Value::Object(
            m.into_iter()
                .filter(|(_, v)| {
                    v.as_str()
                        .is_some_and(|s| s.len() == 7 && s.starts_with('#'))
                })
                .collect(),
        ),
        None => {
            eprintln!(
                "music: theme: no scheme {scheme:?} ({}); the default applies",
                p.display()
            );
            empty
        }
    }
}

/// The file's text, or `None` when music.toml sets no look.
pub fn json(cfg: &Config, schemes: Option<&Path>) -> Option<String> {
    if cfg.theme.scheme.is_none() && !cfg.look.is_set() {
        return None;
    }
    let scheme = cfg.theme.scheme.as_deref().unwrap_or(BUILT_IN);
    let (colours, mode) = match yaml_path(scheme) {
        Some(p) => from_yaml(&p).map_or((empty(), None), |(c, m)| (c, Some(m))),
        None => (colours(scheme, schemes), None),
    };
    let mut v = serde_json::json!({
        "scheme": scheme,
        "colours": colours,
        "style": cfg.look.style.as_deref().unwrap_or("filled"),
        "font": cfg.look.font.as_deref().unwrap_or("rubik"),
    });
    // Only a YAML says light or dark; scheme files are dark (the kit's default).
    if let Some(m) = mode {
        v["mode"] = m.into();
    }
    Some(v.to_string())
}

/// Writes (or removes) `<dir>/theme.json`; `dir` is `<state>/spectra/music`.
pub fn write(cfg: &Config, dir: &Path, schemes: Option<PathBuf>) {
    let f = dir.join("theme.json");
    match json(cfg, schemes.as_deref()) {
        Some(t) => {
            if let Err(e) = spectra_servicekit::fsutil::write_atomic(&f, &t) {
                eprintln!("music: theme: writing {}: {e}", f.display());
            }
        }
        None => {
            let _ = std::fs::remove_file(&f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_only_when_music_toml_sets_a_look() {
        let d = tempfile::tempdir().unwrap();
        let c = spectra_music_core::config::parse_music_toml("").unwrap();
        write(&c, d.path(), None);
        assert!(!d.path().join("theme.json").exists());
        let schemes = d.path().join("schemes");
        std::fs::create_dir_all(&schemes).unwrap();
        std::fs::write(
            schemes.join("nord.json"),
            r##"{"primary":"#88c0d0","bad":"red","surface":"#2e3440"}"##,
        )
        .unwrap();
        let c = spectra_music_core::config::parse_music_toml(
            "[theme]\nscheme = \"nord\"\n[look]\nstyle = \"flat\"\n",
        )
        .unwrap();
        write(&c, d.path(), Some(schemes));
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(d.path().join("theme.json")).unwrap())
                .unwrap();
        assert_eq!(v["scheme"], "nord");
        assert_eq!(v["style"], "flat");
        assert_eq!(v["font"], "rubik");
        assert_eq!(v["colours"]["primary"], "#88c0d0");
        assert!(v["colours"].get("bad").is_none());
        let c = spectra_music_core::config::parse_music_toml("").unwrap();
        write(&c, d.path(), None);
        assert!(!d.path().join("theme.json").exists(), "removed again");
    }

    #[test]
    fn a_base16_yaml_path_gives_its_roles_and_mode() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("latte.yaml");
        let keys = [
            "eff1f5", "ccd0da", "bcc0cc", "9ca0b0", "6c6f85", "4c4f69", "dc8a78", "7287fd",
            "d20f39", "fe640b", "df8e1d", "40a02b", "179299", "1e66f5", "8839ef", "dd7878",
        ];
        let body: String = keys
            .iter()
            .enumerate()
            .map(|(i, h)| format!("  base0{:X}: \"#{h}\"\n", i))
            .collect();
        std::fs::write(&p, format!("variant: \"light\"\npalette:\n{body}")).unwrap();
        let toml = format!("[theme]\nscheme = \"{}\"\n", p.display());
        let c = spectra_music_core::config::parse_music_toml(&toml).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json(&c, None).unwrap()).unwrap();
        assert_eq!(v["colours"]["primary"], "#1e66f5");
        assert_eq!(v["mode"], "light");

        let bad = format!(
            "[theme]\nscheme = \"{}\"\n",
            d.path().join("no.yaml").display()
        );
        let c = spectra_music_core::config::parse_music_toml(&bad).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json(&c, None).unwrap()).unwrap();
        assert_eq!(v["colours"], serde_json::json!({}), "the default applies");
    }
}
