//! The browser login against a fake Audiobookshelf and a fake browser: the
//! whole flow (PKCE verifier, state, cookie), a stray answer ignored, the
//! wait running out, a redirect address ABS doesn't allow, older ABS (no
//! refresh token), a proxy's login page, OpenID off.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use spectra_rt::sync::mpsc::{UnboundedSender, unbounded_channel};
use spectra_secret::{FakeStore, SecretStore};

use super::browser::{ABS_REDIRECT, APP_REDIRECT, PASTE_REDIRECT};
use super::pkce::{challenge, param};
use super::*;
use crate::http::{Request, Response};
use crate::login::{Login, LoginError, login};
use crate::tests::fake_net::{fake_transport, json};

const BASE: &str = "https://abs.example.invalid";

#[derive(Default)]
struct Abs {
    allowed: Vec<String>,
    /// ABS before 2.26: only `token`.
    old: bool,
    auth_methods: &'static str,
    /// What `/auth/openid` was asked: state, challenge.
    asked: Option<(String, String)>,
    verifier_ok: Option<bool>,
    /// Every `redirect_uri` `/auth/openid` was asked with, in turn.
    redirects: Vec<String>,
}

fn status(body: &str, ct: &str, code: u16) -> Response {
    Response {
        status: code,
        content_type: Some(ct.into()),
        body: body.as_bytes().to_vec(),
        ..Default::default()
    }
}

fn reply(abs: &Mutex<Abs>, r: &Request) -> Response {
    let mut a = abs.lock().unwrap();
    let u = r.url.as_str();
    let path = u.split('?').next().unwrap().trim_start_matches(BASE);
    let q = |k: &str| param(u, k).unwrap_or_default();
    match path {
        "/status" => json(&format!(
            r#"{{"app":"audiobookshelf","serverVersion":"2.36.0","authMethods":{}}}"#,
            a.auth_methods
        )),
        "/auth/openid" => {
            a.redirects.push(q("redirect_uri"));
            if !a.allowed.contains(&q("redirect_uri")) {
                return status("Invalid redirect_uri", "text/html", 400);
            }
            assert_eq!(q("response_type"), "code");
            assert_eq!(q("code_challenge_method"), "S256");
            a.asked = Some((q("state"), q("code_challenge")));
            Response {
                status: 302,
                headers: vec![
                    (
                        "location".into(),
                        format!(
                            "https://auth.example.invalid/api/oidc/authorization?client_id=abs&state={}&code_challenge={}",
                            q("state"),
                            q("code_challenge")
                        ),
                    ),
                    (
                        "set-cookie".into(),
                        "connect.sid=s%3Afake; Path=/; HttpOnly".into(),
                    ),
                    (
                        "set-cookie".into(),
                        "auth_method=openid-mobile; Path=/".into(),
                    ),
                ],
                ..Default::default()
            }
        }
        "/auth/openid/callback" => {
            let cookie = r.headers.iter().find(|(n, _)| n == "Cookie");
            if cookie.map(|(_, v)| v.as_str())
                != Some("connect.sid=s%3Afake; auth_method=openid-mobile")
            {
                return status("No session", "text/html", 400);
            }
            let (state, ch) = a.asked.clone().unwrap();
            let ok = q("state") == state && challenge(&q("code_verifier")) == ch;
            a.verifier_ok = Some(ok);
            if !ok || q("code") != "fake-code" {
                return Response {
                    status: 302,
                    headers: vec![(
                        "location".into(),
                        "/login?error=Unauthorized&autoLaunch=0".into(),
                    )],
                    ..Default::default()
                };
            }
            if a.old {
                json(r#"{"user":{"token":"fake-old","accessToken":null,"refreshToken":null}}"#)
            } else {
                json(
                    r#"{"user":{"token":"fake-old","accessToken":"fake-access","refreshToken":"fake-refresh"}}"#,
                )
            }
        }
        "/login" => {
            assert_eq!(r.method, crate::http::Method::Post);
            let tokens = r
                .headers
                .iter()
                .any(|(n, v)| n == "x-return-tokens" && v == "true");
            let body: serde_json::Value =
                serde_json::from_slice(r.body.as_deref().unwrap_or_default()).unwrap();
            if !a.auth_methods.contains("local")
                || body["username"] != "me"
                || body["password"] != "pw"
            {
                return status("Unauthorized", "text/plain", 401);
            }
            assert!(
                tokens,
                "x-return-tokens: true, else the refresh token is only a cookie"
            );
            json(r#"{"user":{"accessToken":"fake-access","refreshToken":"fake-refresh"}}"#)
        }
        "/api/me" => match r.bearer.as_deref() {
            Some("fake-access" | "fake-old") => json("{}"),
            _ => status("Unauthorized", "text/plain", 401),
        },
        _ => status("Not Found", "text/plain", 404),
    }
}

/// What the fake browser does with the provider's address.
type Act = fn(&str, &UnboundedSender<String>);

/// Logs in and answers the right state.
fn logs_in(url: &str, tx: &UnboundedSender<String>) {
    let s = param(url, "state").unwrap();
    tx.send(format!("{APP_REDIRECT}?code=fake-code&state={s}"))
        .unwrap();
}

struct Run {
    r: Result<crate::login::Done, LoginError>,
    store: Arc<FakeStore>,
    said: Vec<String>,
    opened: Vec<String>,
}

async fn run(
    abs: Abs,
    redirect: &str,
    act: Act,
    wait: Duration,
    items: &[(&str, &str)],
) -> (Run, Arc<Mutex<Abs>>) {
    let abs = Arc::new(Mutex::new(abs));
    let a = abs.clone();
    let (t, _) = fake_transport(move |r| reply(&a, r));
    let fake = Arc::new(FakeStore::default());
    for (k, v) in items {
        fake.items
            .lock()
            .unwrap()
            .insert(k.to_string(), v.to_string());
    }
    let store: Arc<dyn SecretStore> = fake.clone();
    let (tx, back) = unbounded_channel();
    let (mut said, mut opened) = (Vec::new(), Vec::new());
    let mut open = |u: &str| {
        opened.push(u.to_string());
        act(u, &tx);
        Ok(())
    };
    let mut say = |s: &str| said.push(s.to_string());
    let mut no_prompt = |_: &str, _: bool| -> std::io::Result<String> { panic!("no questions") };
    let r = login(
        Login {
            name: "books".into(),
            url: format!("{BASE}/"),
            user: None,
            proxy: false,
            abs: true,
            token: false,
            password: false,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut no_prompt,
        Some(Browser {
            open: &mut open,
            paste: Box::new(|| {}),
            back,
            redirect: redirect.into(),
            wait,
            say: &mut say,
        }),
    )
    .await;
    (
        Run {
            r,
            store: fake,
            said,
            opened,
        },
        abs,
    )
}

fn abs_allowing(uri: &str) -> Abs {
    Abs {
        allowed: vec!["audiobookshelf://oauth".into(), uri.into()],
        auth_methods: r#"["local","openid"]"#,
        ..Default::default()
    }
}

const MIN: Duration = Duration::from_secs(60);

#[spectra_rt::test]
async fn browser_login_stores_both_tokens() {
    let (run, abs) = run(abs_allowing(APP_REDIRECT), APP_REDIRECT, logs_in, MIN, &[]).await;
    let d = run.r.unwrap();
    assert_eq!(abs.lock().unwrap().verifier_ok, Some(true));
    let items = run.store.items.lock().unwrap().clone();
    assert_eq!(items["music/books"], "fake-access");
    assert_eq!(items["music/books/refresh"], "fake-refresh");
    assert_eq!(d.server_version.as_deref(), Some("2.36.0"));
    assert!(
        d.config
            .contains("kind = \"audiobookshelf\"\nurl = \"https://abs.example.invalid\"\n")
    );
    assert!(run.opened[0].starts_with("https://auth.example.invalid/api/oidc/authorization?"));
    assert!(run.said.iter().any(|s| s.contains(&run.opened[0])));
}

#[spectra_rt::test]
async fn another_state_is_ignored() {
    fn stray_then_ours(url: &str, tx: &UnboundedSender<String>) {
        tx.send(format!(
            "{PASTE_REDIRECT}?code=fake-code&state=someone-else"
        ))
        .unwrap();
        tx.send("hello".into()).unwrap();
        logs_in(url, tx);
    }
    let (run, _) = run(
        abs_allowing(PASTE_REDIRECT),
        PASTE_REDIRECT,
        stray_then_ours,
        MIN,
        &[],
    )
    .await;
    assert!(run.r.is_ok());
    assert!(run.said.iter().any(|s| s.contains("another login attempt")));
    assert!(
        run.said
            .iter()
            .any(|s| s.contains("paste the whole address"))
    );
    assert!(
        run.said
            .iter()
            .any(|s| s.contains("copy that whole address"))
    );
}

#[spectra_rt::test(paused)]
async fn wait_runs_out() {
    fn stray(_: &str, tx: &UnboundedSender<String>) {
        tx.send(format!("{APP_REDIRECT}?code=fake-code&state=wrong"))
            .unwrap();
    }
    let (run, _) = run(
        abs_allowing(APP_REDIRECT),
        APP_REDIRECT,
        stray,
        5 * MIN,
        &[],
    )
    .await;
    assert_eq!(run.r.err(), Some(LoginError::Oidc(OidcError::TimedOut(5))));
    assert!(run.store.items.lock().unwrap().is_empty());
}

#[spectra_rt::test]
async fn redirect_not_allowed_says_where_to_add_it() {
    let (run, _) = run(
        // Neither ours nor ABS's default allowed: ours is named.
        Abs {
            allowed: vec![PASTE_REDIRECT.into()],
            auth_methods: r#"["openid"]"#,
            ..Default::default()
        },
        APP_REDIRECT,
        logs_in,
        MIN,
        &[],
    )
    .await;
    let e = run.r.err().unwrap();
    assert_eq!(
        e,
        LoginError::Oidc(OidcError::RedirectRejected(APP_REDIRECT.into()))
    );
    let m = e.to_string();
    assert!(
        m.contains("spectramusic://oauth") && m.contains("Allowed Mobile Redirect URIs"),
        "{m}"
    );
    assert!(run.opened.is_empty());
    assert!(run.store.items.lock().unwrap().is_empty());
}

#[spectra_rt::test]
async fn older_abs_token_and_stale_refresh_dropped() {
    let abs = Abs {
        old: true,
        ..abs_allowing(APP_REDIRECT)
    };
    let (run, _) = run(
        abs,
        APP_REDIRECT,
        logs_in,
        MIN,
        &[("music/books/refresh", "stale")],
    )
    .await;
    assert!(run.r.is_ok());
    let items = run.store.items.lock().unwrap().clone();
    assert_eq!(items["music/books"], "fake-old");
    assert!(!items.contains_key("music/books/refresh"));
}

#[spectra_rt::test]
async fn provider_error_and_missing_code() {
    fn denied(url: &str, tx: &UnboundedSender<String>) {
        let s = param(url, "state").unwrap();
        tx.send(format!("{APP_REDIRECT}?code=undefined&state={s}"))
            .unwrap();
    }
    let (run, _) = run(abs_allowing(APP_REDIRECT), APP_REDIRECT, denied, MIN, &[]).await;
    assert!(matches!(run.r, Err(LoginError::Oidc(OidcError::Denied(_)))));
}

#[spectra_rt::test]
async fn proxy_page_and_openid_off() {
    // A forward-auth proxy answers /status with its portal.
    let (t, _) = fake_transport(|_| Response {
        status: 302,
        headers: vec![(
            "location".into(),
            "https://auth.example.invalid/?rd=x".into(),
        )],
        ..Default::default()
    });
    let e = server::status(&t, BASE, &None).await.err();
    assert_eq!(e, Some(OidcError::ProxyInFront));
    let basic = Some(crate::http::Basic {
        user: "u".into(),
        password: "p".into(),
    });
    assert_eq!(
        server::status(&t, BASE, &basic).await.err(),
        Some(OidcError::ProxyRefused)
    );
    let (t, _) = fake_transport(|_| status("<html>login</html>", "text/html", 200));
    assert_eq!(
        server::status(&t, BASE, &None).await.err(),
        Some(OidcError::ProxyInFront)
    );
    let (t, _) = fake_transport(|_| json(r#"{"app":"audiobookshelf","authMethods":["local"]}"#));
    assert_eq!(
        server::status(&t, BASE, &None).await.err(),
        Some(OidcError::NoOpenId)
    );
    let (t, _) = fake_transport(|_| json(r#"{"subsonic-response":{}}"#));
    assert_eq!(
        server::status(&t, BASE, &None).await.err(),
        Some(OidcError::NotAbs)
    );
}

/// A user-and-password login (`local` on in ABS) with these answers.
async fn password_login(abs: Abs, user: &str, pw: &str) -> Run {
    let abs = Arc::new(Mutex::new(abs));
    let a = abs.clone();
    let (t, _) = fake_transport(move |r| reply(&a, r));
    let fake = Arc::new(FakeStore::default());
    let store: Arc<dyn SecretStore> = fake.clone();
    let (user, pw) = (user.to_string(), pw.to_string());
    let mut answers = move |q: &str, _: bool| -> std::io::Result<String> {
        Ok(if q.starts_with("Server user") {
            user.clone()
        } else if q.starts_with("Server password") {
            pw.clone()
        } else {
            panic!("asked {q}")
        })
    };
    let r = login(
        Login {
            name: "books".into(),
            url: BASE.into(),
            user: None,
            proxy: false,
            abs: true,
            token: false,
            password: true,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut answers,
        None,
    )
    .await;
    Run {
        r,
        store: fake,
        said: Vec::new(),
        opened: Vec::new(),
    }
}

#[spectra_rt::test]
async fn user_and_password_store_both_tokens() {
    let run = password_login(abs_allowing(APP_REDIRECT), "me", "pw").await;
    assert!(run.r.is_ok(), "{:?}", run.r.err());
    let items = run.store.items.lock().unwrap().clone();
    assert_eq!(items["music/books"], "fake-access");
    assert_eq!(items["music/books/refresh"], "fake-refresh");
    assert!(run.opened.is_empty(), "no browser");
    let run = password_login(abs_allowing(APP_REDIRECT), "me", "nope").await;
    assert_eq!(
        run.r.err(),
        Some(LoginError::Oidc(OidcError::WrongPassword))
    );
    assert!(run.store.items.lock().unwrap().is_empty());
}

#[spectra_rt::test]
async fn abs_own_answers_are_not_a_proxy() {
    let pkce = super::pkce::Pkce::new();
    // ABS sends errors of the flow to its own login page.
    let (t, _) = fake_transport(|_| Response {
        status: 302,
        headers: vec![(
            "location".into(),
            "/login?error=OpenID%20not%20configured".into(),
        )],
        ..Default::default()
    });
    let e = server::start(&t, BASE, &None, APP_REDIRECT, &pkce)
        .await
        .err();
    assert!(matches!(e, Some(OidcError::Refused(_))), "{e:?}");
    // Express answers its plain errors as text/html.
    let (t, _) = fake_transport(|_| status("Invalid code_challenge_method", "text/html", 400));
    let e = server::start(&t, BASE, &None, APP_REDIRECT, &pkce)
        .await
        .err();
    assert!(matches!(e, Some(OidcError::Refused(_))), "{e:?}");
    // A forward-auth portal on another host is one.
    let (t, _) = fake_transport(|_| Response {
        status: 302,
        headers: vec![(
            "location".into(),
            "https://auth.example.invalid/?rd=x".into(),
        )],
        ..Default::default()
    });
    let e = server::start(&t, BASE, &None, APP_REDIRECT, &pkce)
        .await
        .err();
    assert_eq!(e, Some(OidcError::ProxyInFront));
}

/// A default ABS allows only its own app's `audiobookshelf://oauth`: ours
/// is refused, the login tries ABS's at once and goes on.
#[spectra_rt::test]
async fn refused_return_address_falls_back_to_abs_default() {
    let abs = Abs {
        allowed: vec![ABS_REDIRECT.into()],
        auth_methods: r#"["openid"]"#,
        ..Default::default()
    };
    fn logs_in_abs(url: &str, tx: &UnboundedSender<String>) {
        let s = param(url, "state").unwrap();
        tx.send(format!("{ABS_REDIRECT}?code=fake-code&state={s}"))
            .unwrap();
    }
    let (got, seen) = run(abs, APP_REDIRECT, logs_in_abs, MIN, &[]).await;
    assert!(got.r.is_ok(), "{:?}", got.r.err());
    assert_eq!(
        seen.lock().unwrap().redirects,
        [APP_REDIRECT.to_string(), ABS_REDIRECT.to_string()]
    );
    assert_eq!(
        got.opened.len(),
        1,
        "the page opens once, after the fallback"
    );
    assert_eq!(
        got.store.items.lock().unwrap()["music/books"],
        "fake-access"
    );
    // Without the link handler (pasting) there is nothing to fall back to.
    let abs = Abs {
        allowed: vec![ABS_REDIRECT.into()],
        auth_methods: r#"["openid"]"#,
        ..Default::default()
    };
    let (got, seen) = run(abs, PASTE_REDIRECT, logs_in, MIN, &[]).await;
    assert_eq!(
        got.r.err(),
        Some(LoginError::Oidc(OidcError::RedirectRejected(
            PASTE_REDIRECT.into()
        )))
    );
    assert_eq!(seen.lock().unwrap().redirects.len(), 1);
}

/// Another app's `audiobookshelf://` link (another state) is never used.
#[spectra_rt::test]
async fn a_stray_audiobookshelf_link_is_ignored() {
    fn stray_then_ours(url: &str, tx: &UnboundedSender<String>) {
        tx.send(format!("{ABS_REDIRECT}?code=evil&state=not-ours"))
            .unwrap();
        let s = param(url, "state").unwrap();
        tx.send(format!("{ABS_REDIRECT}?code=fake-code&state={s}"))
            .unwrap();
    }
    let abs = Abs {
        allowed: vec![ABS_REDIRECT.into()],
        auth_methods: r#"["openid"]"#,
        ..Default::default()
    };
    let (got, seen) = run(abs, APP_REDIRECT, stray_then_ours, MIN, &[]).await;
    assert!(got.r.is_ok(), "{:?}", got.r.err());
    assert_eq!(seen.lock().unwrap().verifier_ok, Some(true));
    assert!(got.said.iter().any(|s| s.contains("another login attempt")));
}
