//! Cover art cache: `<state>/music/covers/<cover id>-<size>.jpg`.
//! The shell gets these paths, never URLs. A cover is downloaded once per
//! id and size and kept while the file exists; one the shell can't show
//! (WebP) leaves an empty `<…>.none` marker, so it is not fetched again
//! either (also after a restart). Files are touched when used; pruning
//! (by total size, `[music] cover_cache_mb`) drops the least recently used
//! first, at start and after a sync, never on a fetch.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Pixels; one size for lists and now playing (sharp at 2x in a 300 px slot).
pub const SIZE: u32 = 600;

/// A file name from a cover id: safe characters kept, anything else (and
/// an overlong id) hashed. A scoped id (`<account>:<id>`) is
/// `<account>@<id>`, so older unscoped files only need the account put in
/// front (`migrate`).
pub fn file_name(cover_id: &str) -> String {
    format!("{}-{SIZE}.jpg", stem(cover_id))
}

fn stem(cover_id: &str) -> String {
    match spectra_music_core::provider::ids::split(cover_id) {
        Some((account, rest)) => format!("{account}@{}", plain_stem(rest)),
        None => plain_stem(cover_id),
    }
}

fn plain_stem(cover_id: &str) -> String {
    let safe = !cover_id.is_empty()
        && cover_id.len() <= 128
        && !cover_id.starts_with('.')
        && cover_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if safe {
        cover_id.to_string()
    } else {
        // FNV-1a, enough to tell ids apart in one cache.
        let mut h: u64 = 0xcbf29ce484222325;
        for b in cover_id.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        format!("h{h:016x}")
    }
}

pub fn path(dir: &Path, cover_id: &str) -> PathBuf {
    dir.join(file_name(cover_id))
}

fn none_path(dir: &Path, cover_id: &str) -> PathBuf {
    dir.join(format!("{}-{SIZE}.none", stem(cover_id)))
}

/// The cached file, if there is one.
pub fn cached(dir: &Path, cover_id: &str) -> Option<String> {
    let p = path(dir, cover_id);
    p.is_file().then(|| p.display().to_string())
}

/// The server's image for this id can't be shown (marked earlier).
pub fn is_none(dir: &Path, cover_id: &str) -> bool {
    none_path(dir, cover_id).is_file()
}

pub fn mark_none(dir: &Path, cover_id: &str) {
    if std::fs::create_dir_all(dir).is_ok() {
        let _ = std::fs::write(none_path(dir, cover_id), b"");
    }
}

/// Marks a file as used now (pruning keeps recently used ones).
pub fn touch(path: &Path) {
    if let Ok(f) = std::fs::File::options().write(true).open(path) {
        let _ = f.set_modified(SystemTime::now());
    }
}

/// Whether the shell can show it: JPEG, PNG, GIF or BMP, the formats Qt
/// reads without the extra image-format plugins Quickshell doesn't ship.
/// Navidrome sends its placeholder (and some artist images) as WebP; those
/// count as no cover, so the design's own placeholder shows.
pub fn usable(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"GIF8")
        || bytes.starts_with(b"BM")
}

/// Writes atomically (a temp file renamed over).
pub fn store(dir: &Path, cover_id: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let p = path(dir, cover_id);
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &p)?;
    Ok(p)
}

/// Drops the least recently used files until the cache is at most
/// `max_bytes`. Returns how many went.
pub fn prune(dir: &Path, max_bytes: u64) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let t = m.modified().ok()?;
            m.is_file().then(|| (t, m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= max_bytes {
        return 0;
    }
    files.sort();
    let mut n = 0;
    for (_, len, p) in files {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total = total.saturating_sub(len);
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn names_are_safe() {
        assert_eq!(file_name("al-123_ab"), "al-123_ab-600.jpg");
        let odd = file_name("../../etc/passwd");
        assert!(odd.starts_with('h') && !odd.contains('/'), "{odd}");
        assert_ne!(file_name("a/b"), file_name("a/c"));
        assert!(file_name("").starts_with('h'));
    }

    #[test]
    fn only_formats_qt_reads() {
        assert!(usable(&[0xFF, 0xD8, 0xFF, 0xE0, 0]));
        assert!(usable(b"\x89PNG\r\n\x1a\nrest"));
        assert!(usable(b"GIF89a"));
        assert!(!usable(b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(!usable(b"<html>"));
        assert!(!usable(b""));
    }

    #[test]
    fn none_markers_last() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("covers");
        assert!(!is_none(&dir, "w"));
        mark_none(&dir, "w");
        assert!(is_none(&dir, "w"));
        assert_eq!(cached(&dir, "w"), None);
    }

    fn age(p: &Path, secs: u64) {
        let f = std::fs::File::options().write(true).open(p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(secs))
            .unwrap();
    }

    #[test]
    fn prune_by_size_least_recently_used_first() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("covers");
        let kb = vec![0u8; 1000];
        let x = store(&dir, "x", &kb).unwrap();
        let y = store(&dir, "y", &kb).unwrap();
        let z = store(&dir, "z", &kb).unwrap();
        age(&x, 300);
        age(&y, 200);
        age(&z, 100);
        // x was downloaded first but used just now: it stays.
        touch(&x);
        assert_eq!(prune(&dir, 5000), 0, "under the limit: nothing goes");
        assert_eq!(prune(&dir, 2000), 1);
        assert_eq!(cached(&dir, "y"), None, "the least recently used went");
        assert!(cached(&dir, "x").is_some() && cached(&dir, "z").is_some());
    }
}
