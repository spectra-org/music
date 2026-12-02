//! The browser login's secrets: a PKCE pair (RFC 7636, S256) and the
//! state, fresh per attempt; and reading `code`/`state` back from the
//! address the browser ends at.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// One attempt's secrets. `Debug` hides the verifier.
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

impl std::fmt::Debug for Pkce {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pkce(<hidden>, {:?})", self.challenge)
    }
}

/// `n` random bytes, base64url without padding.
fn random(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system has no random source");
    URL_SAFE_NO_PAD.encode(b)
}

/// The S256 challenge of a verifier.
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

impl Default for Pkce {
    fn default() -> Self {
        Self::new()
    }
}

impl Pkce {
    pub fn new() -> Self {
        // 32 bytes: a 43-character verifier, the RFC's minimum length.
        let verifier = random(32);
        Self {
            challenge: challenge(&verifier),
            verifier,
            state: random(16),
        }
    }
}

/// `%XX` and `+` decoded (invalid escapes stay as they are).
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'+', _) => out.push(b' '),
            (b'%', Some(v)) => {
                out.push(v);
                i += 2;
            }
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Query parameter `key` of an address (decoded); `None` when absent.
pub fn param(url: &str, key: &str) -> Option<String> {
    let q = url.trim().split_once('?')?.1;
    let q = q.split('#').next().unwrap_or("");
    q.split('&').find_map(|p| {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        (decode(k) == key).then(|| decode(v))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc7636_example() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn fresh_pairs() {
        let (a, b) = (Pkce::new(), Pkce::new());
        assert_eq!(a.verifier.len(), 43);
        assert_eq!(a.challenge, challenge(&a.verifier));
        assert_ne!(a.verifier, b.verifier);
        assert_ne!(a.state, b.state);
        assert!(!format!("{a:?}").contains(&a.verifier));
    }

    #[test]
    fn params() {
        let u = "spectramusic://oauth?code=a%2Fb+c&state=xy%3D#frag";
        assert_eq!(param(u, "code").as_deref(), Some("a/b c"));
        assert_eq!(param(u, "state").as_deref(), Some("xy="));
        assert_eq!(param(u, "error"), None);
        assert_eq!(param("no query", "code"), None);
        assert_eq!(param("x?code=%zz%4", "code").as_deref(), Some("%zz%4"));
        assert_eq!(
            param(" http://localhost/spectra-music?state=s&code=c\n", "code").as_deref(),
            Some("c")
        );
    }
}
