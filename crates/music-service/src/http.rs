//! Injected HTTP: tests pass a fake, the daemon passes `system_transport()`.
//! Subsonic is plain GETs; redirects are not followed (a proxy's login
//! redirect is a refusal, and the password must not go to another host).

use std::fmt;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use spectra_rt::BoxFuture;

/// HTTP Basic credentials; `Debug` never shows the password.
#[derive(Clone, PartialEq, Eq)]
pub struct Basic {
    pub user: String,
    pub password: String,
}

impl fmt::Debug for Basic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Basic({:?}, <hidden>)", self.user)
    }
}

impl Basic {
    /// The `Authorization` header value.
    pub fn header(&self) -> String {
        let raw = format!("{}:{}", self.user, self.password);
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(raw)
        )
    }
}

/// The HTTP method (Subsonic only GETs; Audiobookshelf also posts and
/// patches JSON).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Method {
    #[default]
    Get,
    Post,
    Patch,
    Delete,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// Holds the Subsonic token or API key: never logged.
    pub url: String,
    pub basic: Option<Basic>,
    pub method: Method,
    /// `Authorization: Bearer` (Audiobookshelf; never with `basic`).
    pub bearer: Option<String>,
    /// A JSON body (`Content-Type: application/json`).
    pub body: Option<Vec<u8>>,
    /// More headers (`Cookie`, `x-refresh-token`): never logged.
    pub headers: Vec<(String, String)>,
}

impl Request {
    /// A plain GET.
    pub fn get(url: impl Into<String>, basic: Option<Basic>) -> Self {
        Self {
            url: url.into(),
            basic,
            method: Method::Get,
            bearer: None,
            body: None,
            headers: Vec::new(),
        }
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.url.split('?').next().unwrap_or("");
        let bearer = if self.bearer.is_some() {
            ", Bearer(<hidden>)"
        } else {
            ""
        };
        write!(
            f,
            "Request({:?} {path}?<hidden>, {:?}{bearer})",
            self.method, self.basic
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Response {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    /// `Location`, every `Set-Cookie` (the login) and `WWW-Authenticate`
    /// (a proxy's Basic login); names lowercase.
    pub headers: Vec<(String, String)>,
}

impl Response {
    /// The first value of header `name` (lowercase).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Why no answer came. Never contains the URL or anything from the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetError {
    Timeout,
    /// Our own words for the kind: "connection error", "DNS error", ...
    Network(&'static str),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout => f.write_str("timeout"),
            Self::Network(k) => f.write_str(k),
        }
    }
}

pub type Transport =
    Arc<dyn Fn(Request) -> BoxFuture<'static, Result<Response, NetError>> + Send + Sync>;

const USER_AGENT: &str = "Spectra music";
/// Covers and library pages; never audio (mpv streams that).
const BODY_LIMIT: u64 = 32 * 1024 * 1024;

/// Blocking ureq on the blocking pool, 30 s per request; any status is a
/// response (the caller decides), redirects are returned, not followed.
pub fn system_transport() -> Transport {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent(USER_AGENT)
        .build();
    let agent = ureq::Agent::from(config);
    Arc::new(move |req: Request| {
        let agent = agent.clone();
        Box::pin(async move {
            spectra_rt::spawn_blocking(move || send(&agent, req))
                .await
                .map_err(|_| NetError::Network("request task failed"))?
        })
    })
}

fn send(agent: &ureq::Agent, req: Request) -> Result<Response, NetError> {
    let auth = match (&req.basic, &req.bearer) {
        (Some(a), _) => Some(a.header()),
        (None, Some(t)) => Some(format!("Bearer {t}")),
        (None, None) => None,
    };
    let mut resp = match req.method {
        Method::Get => {
            let mut b = agent.get(&req.url);
            if let Some(a) = &auth {
                b = b.header("Authorization", a);
            }
            for (k, v) in &req.headers {
                b = b.header(k, v);
            }
            b.call()
        }
        Method::Delete => {
            let mut b = agent.delete(&req.url);
            if let Some(a) = &auth {
                b = b.header("Authorization", a);
            }
            for (k, v) in &req.headers {
                b = b.header(k, v);
            }
            b.call()
        }
        Method::Post | Method::Patch => {
            let mut b = if req.method == Method::Post {
                agent.post(&req.url)
            } else {
                agent.patch(&req.url)
            };
            if let Some(a) = &auth {
                b = b.header("Authorization", a);
            }
            for (k, v) in &req.headers {
                b = b.header(k, v);
            }
            let body = req.body.clone().unwrap_or_default();
            b.header("Content-Type", "application/json").send(&body[..])
        }
    }
    .map_err(|e| error_kind(&e))?;
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let status = resp.status().as_u16();
    let headers = ["location", "set-cookie", "www-authenticate"]
        .iter()
        .flat_map(|n| {
            resp.headers()
                .get_all(*n)
                .iter()
                .filter_map(|v| v.to_str().ok())
                .map(|v| (n.to_string(), v.to_string()))
                .collect::<Vec<_>>()
        })
        .collect();
    let body = resp
        .body_mut()
        .with_config()
        .limit(BODY_LIMIT)
        .read_to_vec()
        .map_err(|e| error_kind(&e))?;
    Ok(Response {
        status,
        content_type,
        body,
        headers,
    })
}

/// Our own words only, never the text of `e` (ureq errors can embed the URL).
fn error_kind(e: &ureq::Error) -> NetError {
    NetError::Network(match e {
        ureq::Error::Timeout(_) => return NetError::Timeout,
        ureq::Error::HostNotFound => "DNS error",
        ureq::Error::ConnectionFailed => "connection error",
        ureq::Error::Tls(_)
        | ureq::Error::Rustls(_)
        | ureq::Error::Pem(_)
        | ureq::Error::TlsRequired => "TLS error",
        ureq::Error::Protocol(_) => "protocol error",
        ureq::Error::BodyExceedsLimit(_) => "reply too large",
        ureq::Error::Io(io) => match io.kind() {
            ErrorKind::TimedOut => return NetError::Timeout,
            ErrorKind::ConnectionRefused
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::NotConnected
            | ErrorKind::BrokenPipe
            | ErrorKind::UnexpectedEof
            | ErrorKind::AddrNotAvailable
            | ErrorKind::HostUnreachable
            | ErrorKind::NetworkUnreachable
            | ErrorKind::NetworkDown => "connection error",
            _ => "network error",
        },
        _ => "error",
    })
}

// Real requests, but only to a listener on 127.0.0.1.
#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    fn proxied() -> bool {
        ureq::Proxy::try_from_env().is_some()
    }

    fn serve(response: String) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buf = [0; 4096];
            while !String::from_utf8_lossy(&request).contains("\r\n\r\n") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buf[..n]),
                }
            }
            // A body (POST, PATCH): as long as Content-Length says.
            let head = String::from_utf8_lossy(&request).to_ascii_lowercase();
            let want = head
                .split("\r\n")
                .find_map(|l| l.strip_prefix("content-length: "))
                .and_then(|n| n.trim().parse::<usize>().ok())
                .unwrap_or(0);
            let end = head.find("\r\n\r\n").map_or(0, |i| i + 4);
            while request.len() < end + want {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => request.extend_from_slice(&buf[..n]),
                }
            }
            tx.send(String::from_utf8_lossy(&request).to_string())
                .unwrap();
            stream.write_all(response.as_bytes()).unwrap();
        });
        (format!("http://127.0.0.1:{port}/rest/ping?u=me"), rx)
    }

    #[spectra_rt::test]
    async fn get_with_basic_auth() {
        if proxied() {
            return;
        }
        let body = r#"{"subsonic-response":{"status":"ok"}}"#;
        let (url, rx) = serve(format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ));
        let resp = system_transport()(Request::get(
            url,
            Some(Basic {
                user: "me".into(),
                password: "fake-proxy-password".into(),
            }),
        ))
        .await
        .unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, body.as_bytes());
        assert_eq!(resp.content_type.as_deref(), Some("application/json"));
        let raw = rx.recv().unwrap();
        assert!(raw.starts_with("GET /rest/ping?u=me HTTP/1.1\r\n"), "{raw}");
        // base64("me:fake-proxy-password")
        assert!(
            raw.to_ascii_lowercase()
                .contains("\r\nauthorization: basic bwu6zmfrzs1wcm94es1wyxnzd29yza==\r\n"),
            "{raw}"
        );
    }

    #[spectra_rt::test]
    async fn redirect_is_returned_not_followed() {
        if proxied() {
            return;
        }
        let (url, _rx) = serve(
            "HTTP/1.1 302 Found\r\nLocation: https://auth.example.invalid/\r\nSet-Cookie: a=1; Path=/\r\nSet-Cookie: b=2\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                .into(),
        );
        let resp = system_transport()(Request::get(url, None)).await.unwrap();
        assert_eq!(resp.status, 302);
        assert_eq!(
            resp.header("location"),
            Some("https://auth.example.invalid/")
        );
        let cookies: Vec<&str> = resp
            .headers
            .iter()
            .filter(|(n, _)| n == "set-cookie")
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(cookies, ["a=1; Path=/", "b=2"]);
    }

    #[spectra_rt::test]
    async fn post_json_with_bearer() {
        if proxied() {
            return;
        }
        let (url, rx) =
            serve("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK".into());
        let resp = system_transport()(Request {
            method: Method::Post,
            bearer: Some("fake-token".into()),
            body: Some(br#"{"a":1}"#.to_vec()),
            headers: vec![("x-refresh-token".into(), "fake-refresh".into())],
            ..Request::get(url, None)
        })
        .await
        .unwrap();
        assert_eq!(resp.status, 200);
        let raw = rx.recv().unwrap();
        let low = raw.to_ascii_lowercase();
        assert!(
            raw.starts_with("POST /rest/ping?u=me HTTP/1.1\r\n"),
            "{raw}"
        );
        assert!(
            low.contains("\r\nauthorization: bearer fake-token\r\n"),
            "{raw}"
        );
        assert!(
            low.contains("\r\ncontent-type: application/json\r\n"),
            "{raw}"
        );
        assert!(
            low.contains("\r\nx-refresh-token: fake-refresh\r\n"),
            "{raw}"
        );
        assert!(raw.ends_with(r#"{"a":1}"#), "{raw}");
    }

    #[test]
    fn debug_hides_secrets() {
        let r = Request::get(
            "https://m.invalid/rest/ping?u=me&t=abc&s=def",
            Some(Basic {
                user: "me".into(),
                password: "fake-pw".into(),
            }),
        );
        let d = format!("{r:?}");
        assert!(!d.contains("abc") && !d.contains("fake-pw"), "{d}");
        let b = Request {
            bearer: Some("fake-token".into()),
            ..Request::get("https://a.invalid/api/me", None)
        };
        let d = format!("{b:?}");
        assert!(!d.contains("fake-token") && d.contains("Bearer"), "{d}");
    }
}
