//! mpv's log, copied to a file with credentials cut.

use std::path::PathBuf;

use spectra_rt::io::{AsyncBufReadExt, BufReader, NextLine};

/// The mpv log is started over once it is bigger than this.
const MPV_LOG_MAX: u64 = 4 * 1024 * 1024;

/// Copies mpv's messages to `path` (only the owner can read it), redacted.
pub(super) async fn write_log(path: PathBuf, out: spectra_rt::process::ChildStdout) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let big = std::fs::metadata(&path).is_ok_and(|m| m.len() > MPV_LOG_MAX);
    let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(!big)
        .write(true)
        .truncate(big)
        .mode(0o600)
        .open(&path)
    else {
        eprintln!("music: player: cannot open the mpv log");
        return;
    };
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = writeln!(f, "--- mpv started (unix {since})");
    let mut lines = BufReader::new(out).lines();
    while let Ok(Some(l)) = lines.next_line().await {
        let _ = writeln!(f, "{}", redact(&l));
    }
}

/// A log line without credentials: an `Authorization` header's value and
/// every URL's query (the Subsonic token, salt or apiKey) are cut.
pub(super) fn redact(l: &str) -> String {
    let mut s = match l.to_ascii_lowercase().find("authorization") {
        Some(i) => format!("{}Authorization: <hidden>", &l[..i]),
        None => l.to_string(),
    };
    let mut from = 0;
    while let Some(i) = s[from..].find("://").map(|i| i + from) {
        let end = s[i..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ']'))
            .map_or(s.len(), |e| e + i);
        match s[i..end].find('?') {
            Some(q) => {
                s.replace_range(i + q + 1..end, "<hidden>");
                from = i + q + 1 + "<hidden>".len();
            }
            None => from = end,
        }
    }
    s
}
