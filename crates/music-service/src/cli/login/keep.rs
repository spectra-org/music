//! Where `spectra-music login` puts the account: into the app's
//! `music/accounts.json`, unless music.toml declares
//! it (then only the keyring changed). Never into music.toml.

use anyhow::Context;
use spectra_music_core::config::overlay::{self, Added, FILE};

/// What `login` did with the account.
#[derive(Debug, PartialEq)]
pub(super) enum Kept {
    /// music.toml declares it: only the keyring changed.
    Declared,
    /// New in the app's accounts.json.
    Added,
    /// The app had it: only the keyring changed.
    There,
}

/// Adds the logged-in account (`config`: login's `[[music.accounts]]`
/// lines) to the app's accounts file in `dir`, unless music.toml has it.
pub(super) fn keep(dir: &std::path::Path, config: &str, declared: bool) -> anyhow::Result<Kept> {
    if declared {
        return Ok(Kept::Declared);
    }
    let c = spectra_music_core::config::parse_spectra_toml(config)?;
    let a = c.accounts.first().context("login gave no account")?;
    let path = dir.join(FILE);
    let mut ov = overlay::load(&path);
    if ov.added.iter().any(|x| x.name == a.name) {
        return Ok(Kept::There);
    }
    ov.add(Added::from_config(a))
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    overlay::save(&path, &ov)?;
    Ok(Kept::Added)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINES: &str = "[music]\nenable = true\n\n[[music.accounts]]\nname = \"home\"\nurl = \"https://music.example.net\"\nusername = \"me\"\n";

    #[test]
    fn a_cli_login_lands_in_the_app_not_the_config() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(keep(dir.path(), LINES, false).unwrap(), Kept::Added);
        let ov = overlay::load(&dir.path().join(FILE));
        assert_eq!(ov.added[0].username.as_deref(), Some("me"));
        assert!(!ov.added[0].adopted);
        assert_eq!(keep(dir.path(), LINES, false).unwrap(), Kept::There);
        let other = tempfile::tempdir().unwrap();
        assert_eq!(keep(other.path(), LINES, true).unwrap(), Kept::Declared);
        assert!(!other.path().join(FILE).exists());
    }
}
