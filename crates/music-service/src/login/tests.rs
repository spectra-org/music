//! Login tests: passwords checked against a fake server, stored in a fake
//! keyring, the config lines printed; logout.

use std::sync::Mutex;

use spectra_secret::FakeStore;

use super::*;
use crate::http::{Request, Response};

fn transport(status: u16, body: &'static str) -> (Transport, Arc<Mutex<Vec<Request>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    let t: Transport = Arc::new(move |r: Request| {
        s.lock().unwrap().push(r);
        Box::pin(async move {
            Ok(Response {
                status,
                content_type: None,
                body: body.as_bytes().to_vec(),
                ..Default::default()
            })
        })
    });
    (t, seen)
}

const OK: &str = r#"{"subsonic-response":{"status":"ok","serverVersion":"0.55.2"}}"#;

fn answers(a: &'static [&'static str]) -> impl FnMut(&str, bool) -> std::io::Result<String> {
    let mut i = 0;
    move |_, _| {
        i += 1;
        Ok(a[i - 1].to_string())
    }
}

#[spectra_rt::test]
async fn stores_both_and_prints_lines() {
    let fake = Arc::new(FakeStore::default());
    let store: Arc<dyn SecretStore> = fake.clone();
    let (t, seen) = transport(200, OK);
    let mut p = answers(&["fake-nd", "alice", "fake-authelia"]);
    let d = login(
        Login {
            name: "home".into(),
            url: "https://music.example.invalid/".into(),
            user: Some("me".into()),
            proxy: true,
            abs: false,
            token: false,
            password: false,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut p,
        None,
    )
    .await
    .unwrap();
    let items = fake.items.lock().unwrap().clone();
    assert_eq!(items["music/home"], "fake-nd");
    assert_eq!(items["music/home/proxy"], "fake-authelia");
    assert_eq!(
        seen.lock().unwrap()[0].basic.as_ref().unwrap().user,
        "alice"
    );
    assert_eq!(d.server_version.as_deref(), Some("0.55.2"));
    assert_eq!(
        d.config,
        "[music]\nenable = true\n\n[[music.accounts]]\nname = \"home\"\nurl = \"https://music.example.invalid\"\nusername = \"me\"\nproxy_auth = \"basic\"\nproxy_username = \"alice\"\n"
    );
    let c: crate::Config = toml::from_str(
        &d.config
            .replace("[music]\n", "")
            .replace("music.accounts", "accounts"),
    )
    .unwrap();
    c.validate().unwrap();
    assert!(logout(&store, "home").await.unwrap());
    assert!(fake.items.lock().unwrap().is_empty());
    assert!(!logout(&store, "home").await.unwrap());
}

#[spectra_rt::test]
async fn same_proxy_password_and_refusals() {
    let fake = Arc::new(FakeStore::default());
    let store: Arc<dyn SecretStore> = fake.clone();
    let (t, _) = transport(200, OK);
    let mut p = answers(&["pw", "", ""]);
    let d = login(
        Login {
            name: "home".into(),
            url: "https://m.invalid".into(),
            user: Some("me".into()),
            proxy: true,
            abs: false,
            token: false,
            password: false,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut p,
        None,
    )
    .await
    .unwrap();
    assert!(
        d.config
            .ends_with("proxy_auth = \"basic\"\nproxy_same = true\n"),
        "{}",
        d.config
    );
    assert_eq!(fake.items.lock().unwrap().len(), 1);
    let (t, _) = transport(401, "<html>");
    let mut p = answers(&["pw"]);
    let e = login(
        Login {
            name: "x".into(),
            url: "https://m.invalid".into(),
            user: Some("me".into()),
            proxy: false,
            abs: false,
            token: false,
            password: false,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut p,
        None,
    )
    .await
    .err()
    .unwrap();
    assert_eq!(e, LoginError::Server(SourceError::ProxyAuth));
    assert!(
        !fake.items.lock().unwrap().contains_key("music/x"),
        "nothing stored"
    );
    let (t, _) = transport(200, OK);
    let e = login(
        Login {
            name: "x".into(),
            url: "http://m.invalid".into(),
            user: Some("me".into()),
            proxy: false,
            abs: false,
            token: false,
            password: false,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut answers(&[]),
        None,
    )
    .await
    .err()
    .unwrap();
    assert!(matches!(e, LoginError::BadUrl(_)));
}

#[spectra_rt::test]
async fn audiobookshelf_token_and_proxy() {
    let fake = Arc::new(FakeStore::default());
    let store: Arc<dyn SecretStore> = fake.clone();
    let (t, seen) = transport(200, "{}");
    let mut p = answers(&["fake-token", "alice", "fake-authelia"]);
    let d = login(
        Login {
            name: "books".into(),
            url: "https://abs.example.invalid/".into(),
            user: None,
            proxy: true,
            abs: true,
            token: true,
            password: false,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut p,
        None,
    )
    .await
    .unwrap();
    let items = fake.items.lock().unwrap().clone();
    assert_eq!(items["music/books"], "fake-token");
    assert_eq!(items["music/books/proxy"], "fake-authelia");
    let r = seen.lock().unwrap()[0].clone();
    assert_eq!(r.url, "https://abs.example.invalid/api/me?token=fake-token");
    assert_eq!(r.basic.unwrap().user, "alice");
    let c: crate::Config = toml::from_str(
        &d.config
            .replace("[music]\nenable = true\n", "")
            .replace("music.accounts", "accounts"),
    )
    .unwrap();
    c.validate().unwrap();
    assert_eq!(c.accounts[0].kind.as_str(), "audiobookshelf");
    // Refused: nothing stored.
    let fake = Arc::new(FakeStore::default());
    let store: Arc<dyn SecretStore> = fake.clone();
    let (t, _) = transport(401, "Unauthorized");
    let mut p = answers(&["bad"]);
    let e = login(
        Login {
            name: "books".into(),
            url: "https://abs.example.invalid".into(),
            user: None,
            proxy: false,
            abs: true,
            token: true,
            password: false,
        },
        t,
        Arc::new(|| "s".into()),
        &store,
        &mut p,
        None,
    )
    .await;
    assert_eq!(e.err(), Some(LoginError::Server(SourceError::Auth)));
    assert!(fake.items.lock().unwrap().is_empty());
}
