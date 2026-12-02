//! `music/accounts.json` through the accounts kit's store: read and
//! written whole (0600, a temp file renamed over the old one).

use std::path::Path;

use spectra_accounts::store;

use super::Overlay;

/// The file's name in `<state>/music`.
pub const FILE: &str = store::FILE;

fn from_store(s: &store::Store) -> Result<Overlay, serde_json::Error> {
    serde_json::from_value(serde_json::to_value(s)?)
}

/// Reads the overlay; missing or unreadable: none (unreadable logged).
pub fn load(path: &Path) -> Overlay {
    from_store(&store::load(path, "music")).unwrap_or_else(|e| {
        eprintln!("music: {}: {e}; ignored", path.display());
        Overlay::default()
    })
}

pub fn save(path: &Path, ov: &Overlay) -> std::io::Result<()> {
    let s: store::Store = serde_json::to_value(ov)
        .and_then(serde_json::from_value)
        .map_err(std::io::Error::other)?;
    store::save(path, &s)
}
