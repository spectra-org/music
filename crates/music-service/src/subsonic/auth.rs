//! Token auth: a fresh salt per request, `md5(password + salt)`, and the
//! percent-encoding of query values.

use std::sync::Arc;

use md5::{Digest, Md5};

/// A fresh salt per request; tests pass a fixed one.
pub type Salt = Arc<dyn Fn() -> String + Send + Sync>;

/// 12 random bytes as hex.
pub fn random_salt() -> Salt {
    Arc::new(|| {
        let mut b = [0u8; 12];
        // No entropy is not worth failing a request over: the salt only
        // has to differ between requests.
        if getrandom::fill(&mut b).is_err() {
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            b[..12].copy_from_slice(&t.to_le_bytes()[..12]);
        }
        hex(&b)
    })
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `md5(password + salt)` as lowercase hex (the Subsonic token).
pub fn token(password: &str, salt: &str) -> String {
    hex(&Md5::digest(format!("{password}{salt}").as_bytes()))
}

/// Percent-encodes everything but the unreserved characters.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
