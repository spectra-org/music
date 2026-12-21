//! Each outcome against a fake server (never a real one).

use std::sync::{Arc, Mutex};

use super::*;

fn reply(status: u16, ct: &str, body: &str) -> Result<Response, NetError> {
    Ok(Response {
        status,
        content_type: Some(ct.into()),
        body: body.as_bytes().to_vec(),
        ..Default::default()
    })
}

/// A transport answering every request with `r`; the URLs asked are kept.
fn fake(
    r: impl Fn(&Request) -> Result<Response, NetError> + Send + Sync + 'static,
) -> (Transport, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    let r = Arc::new(r);
    let t: Transport = Arc::new(move |req: Request| {
        s.lock().unwrap().push(req.url.clone());
        let out = r(&req);
        Box::pin(async move { out })
    });
    (t, seen)
}

fn salt() -> Salt {
    Arc::new(|| "salt".into())
}

fn sub(creds: Option<Creds>, basic: Option<Basic>) -> Target {
    Target {
        abs: false,
        url: "https://music.example.invalid/".into(),
        basic,
        creds,
    }
}

fn user() -> Option<Creds> {
    Some(Creds::Token {
        user: "me".into(),
        password: "pw".into(),
    })
}

const OK: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","type":"navidrome","serverVersion":"0.55.2","openSubsonic":true}}"#;
const WRONG: &str = r#"{"subsonic-response":{"status":"failed","type":"navidrome","serverVersion":"0.55.2","error":{"code":40,"message":"Wrong username or password"}}}"#;

#[spectra_rt::test]
async fn subsonic_ok_names_the_server() {
    let (t, seen) = fake(|_| reply(200, "application/json", OK));
    let c = run(&t, &salt(), sub(user(), None)).await;
    assert!(c.ok, "{c:?}");
    assert_eq!(c.server.as_deref(), Some("Navidrome 0.55.2"));
    assert!(c.open_subsonic && c.latency_ms.is_some() && c.problem.is_none());
    let u = seen.lock().unwrap()[0].clone();
    assert!(
        u.starts_with("https://music.example.invalid/rest/ping.view?"),
        "{u}"
    );
    assert!(u.contains("&u=me&t=") && !u.contains("pw"), "{u}");
}

#[spectra_rt::test]
async fn subsonic_wrong_password_and_no_credentials() {
    let (t, _) = fake(|_| reply(200, "application/json", WRONG));
    let c = run(&t, &salt(), sub(user(), None)).await;
    assert!(!c.ok);
    assert_eq!(c.problem.as_deref(), Some("auth"));
    assert_eq!(c.server.as_deref(), Some("Navidrome 0.55.2"), "it answered");
    let c = run(&t, &salt(), sub(None, None)).await;
    assert!(c.ok);
    assert_eq!(c.warn.as_deref(), Some("unchecked"));
}

#[spectra_rt::test]
async fn what_is_in_front_or_not_there() {
    let basic = Some(Basic {
        user: "me".into(),
        password: "x".into(),
    });
    for (status, ct, body, b, want) in [
        (404, "text/plain", "", None, "not_found"),
        (302, "text/html", "", None, "not_subsonic"),
        // A 401 without HTTP Basic is no login Spectra can answer.
        (401, "text/html", "<html>login</html>", None, "blocked"),
        (403, "text/html", "", basic.clone(), "blocked"),
        (
            200,
            "text/html",
            "<html>Authelia</html>",
            None,
            "not_subsonic",
        ),
        (
            200,
            "application/json",
            "{\"hello\":1}",
            None,
            "not_subsonic",
        ),
    ] {
        let (t, _) = fake(move |_| reply(status, ct, body));
        let c = run(&t, &salt(), sub(user(), b)).await;
        assert_eq!(c.problem.as_deref(), Some(want), "{status} {body}");
        assert!(!c.ok);
    }
}

#[spectra_rt::test]
async fn a_redirect_to_a_login_is_a_login_page() {
    let (t, _) = fake(|_| {
        Ok(Response {
            status: 302,
            headers: vec![(
                "location".into(),
                "https://auth.example.invalid/login?rd=x".into(),
            )],
            ..Default::default()
        })
    });
    let c = run(&t, &salt(), sub(user(), None)).await;
    assert_eq!(c.problem.as_deref(), Some("login_page"));
    let (t, _) = fake(|_| {
        Ok(Response {
            status: 302,
            headers: vec![("location".into(), "/app/".into())],
            ..Default::default()
        })
    });
    let c = run(&t, &salt(), abs(None)).await;
    assert_eq!(c.problem.as_deref(), Some("not_abs"));
}

#[spectra_rt::test]
async fn network_problems_in_our_words() {
    for (e, want) in [
        (NetError::Timeout, "timeout"),
        (NetError::Network("TLS error"), "tls"),
        (NetError::Network("DNS error"), "dns"),
        (NetError::Network("connection error"), "connection"),
    ] {
        let (t, _) = fake(move |_| Err(e.clone()));
        let c = run(&t, &salt(), sub(user(), None)).await;
        assert_eq!(c.problem.as_deref(), Some(want));
    }
    let (t, seen) = fake(|_| reply(200, "application/json", OK));
    let mut bad = sub(None, None);
    bad.url = "http://music.example.invalid".into();
    let c = run(&t, &salt(), bad).await;
    assert_eq!(c.problem.as_deref(), Some("bad_url"));
    assert!(seen.lock().unwrap().is_empty(), "nothing asked");
}

const STATUS: &str = r#"{"app":"audiobookshelf","serverVersion":"2.17.5","isInit":true,"authMethods":["local","openid"]}"#;

fn abs(token: Option<&str>) -> Target {
    Target {
        abs: true,
        url: "https://abs.example.invalid".into(),
        basic: None,
        creds: token.map(|t| Creds::ApiKey(t.into())),
    }
}

#[spectra_rt::test]
async fn audiobookshelf_status_and_token() {
    let (t, seen) = fake(|r| {
        if r.url.ends_with("/status") {
            reply(200, "application/json", STATUS)
        } else if r.bearer.as_deref() == Some("good") {
            reply(200, "application/json", "{\"id\":\"u\"}")
        } else {
            reply(401, "text/plain", "Unauthorized")
        }
    });
    let c = run(&t, &salt(), abs(None)).await;
    assert!(c.ok && c.openid && c.warn.is_none(), "{c:?}");
    assert_eq!(c.server.as_deref(), Some("Audiobookshelf 2.17.5"));
    let c = run(&t, &salt(), abs(Some("good"))).await;
    assert!(c.ok, "{c:?}");
    let c = run(&t, &salt(), abs(Some("bad"))).await;
    assert_eq!(c.problem.as_deref(), Some("auth"));
    assert!(
        seen.lock().unwrap().iter().all(|u| !u.contains("good")),
        "token never in a URL"
    );
}

#[spectra_rt::test]
async fn audiobookshelf_without_openid_and_not_abs() {
    let (t, _) = fake(|_| {
        reply(
            200,
            "application/json",
            r#"{"app":"audiobookshelf","serverVersion":"2.1","authMethods":["local"]}"#,
        )
    });
    let c = run(&t, &salt(), abs(None)).await;
    assert!(c.ok);
    assert_eq!(c.warn.as_deref(), Some("no_openid"));
    let (t, _) = fake(|_| reply(200, "application/json", OK));
    let c = run(&t, &salt(), abs(None)).await;
    assert_eq!(c.problem.as_deref(), Some("not_abs"));
}

#[spectra_rt::test]
async fn only_http_basic_in_front_asks_for_a_proxy_login() {
    let basic_401 = |_: &Request| {
        Ok(Response {
            status: 401,
            content_type: Some("text/html".into()),
            body: b"<html>401</html>".to_vec(),
            headers: vec![("www-authenticate".into(), "Basic realm=\"x\"".into())],
        })
    };
    let (t, _) = fake(basic_401);
    let c = run(&t, &salt(), abs(None)).await;
    assert_eq!(c.problem.as_deref(), Some("login_page"));
    let mut with = abs(None);
    with.basic = Some(Basic {
        user: "me".into(),
        password: "x".into(),
    });
    let (t, _) = fake(basic_401);
    assert_eq!(
        run(&t, &salt(), with).await.problem.as_deref(),
        Some("proxy_auth")
    );
    // A redirect to Audiobookshelf's own login page (the web UI's address
    // was given) is the wrong address, not a proxy.
    let (t, _) = fake(|_| {
        Ok(Response {
            status: 302,
            headers: vec![(
                "location".into(),
                "https://abs.example.invalid/audiobookshelf/login".into(),
            )],
            ..Default::default()
        })
    });
    assert_eq!(
        run(&t, &salt(), abs(None)).await.problem.as_deref(),
        Some("not_abs")
    );
}

#[spectra_rt::test]
async fn audiobookshelf_says_how_one_signs_in() {
    for (methods, local, openid) in [
        (r#"["local","openid"]"#, true, true),
        (r#"["openid"]"#, false, true),
        (r#"["local"]"#, true, false),
    ] {
        let body = format!(
            r#"{{"app":"audiobookshelf","serverVersion":"2.30.0","authMethods":{methods}}}"#
        );
        let (t, _) = fake(move |_| reply(200, "application/json", &body));
        let c = run(&t, &salt(), abs(None)).await;
        assert!(c.ok, "{c:?}");
        assert_eq!((c.local, c.openid), (local, openid), "{methods}");
    }
}
